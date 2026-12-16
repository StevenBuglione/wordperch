import 'dart:async';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/study.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../components.dart';
import '../library_session.dart';
import '../reading_page.dart';
import 'layout.dart';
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
    super.key,
  });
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
  int cursor = 0;
  final kept = <(String, int, String)>{};
  ({StudyPlan plan, Json input, int cursor})? parent;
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
      loadChoices();
    } else {
      change(request);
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
    } on ApiFailure {
      /* Older server. */
    }
    if (!mounted) return;
    if (choices?['upTo'] == null) {
      await change(request);
    } else {
      setState(() => scopes = choices);
    }
  }

  Future<void> change(Json next, {StudyPlan? restore, int position = 0}) async {
    unawaited(active?.cancel());
    if (next['mode'] == 'quiz' &&
        result?.blocks.isNotEmpty == true &&
        plan != null) {
      parent = (plan: plan!, input: request, cursor: cursor);
    } else if (next['mode'] != 'quiz') {
      parent = null;
    }
    final run = study.start();
    setState(() {
      request = next;
      cursor = position;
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
          : await study.restore(restore);
      if (current()) {
        setState(() {
          result = answer;
          plan = restore ?? run.plan;
        });
      }
    } catch (e) {
      if (!current()) return;
      setState(() {
        result = null;
        error = restore != null
            ? 'This answer expired or couldn’t be verified. No new request was sent to a model.'
            : next['resumeOnly'] == true
            ? 'This quiz is no longer available. No new round was started.'
            : switch (e is ApiFailure ? e.code : '') {
                'intelligence_confirmation_required' =>
                  'This model needs approval before it can use your passages.',
                'intelligence_conflict' =>
                  'Your reading or model settings changed. Start again to use the latest version.',
                'study_unchecked' =>
                  'This answer didn’t pass WordPerch’s checks, so it isn’t shown.',
                'provider_grant_required' =>
                  'You no longer have access to this model. You can still review the original passages.',
                _ => humanError(e),
              };
      });
    }
  }

  void finish() {
    final prior = parent;
    if (prior != null) {
      change(prior.input, restore: prior.plan, position: prior.cursor);
    } else if (widget.initial['mode'] != 'quiz') {
      change({...widget.initial, 'choice': 'source'});
    } else {
      widget.onClose();
    }
  }

  Future<void> read(Json source) async {
    if (opening) return;
    opening = true;
    try {
      final book = CatalogBook.fromJson(
        (await widget.session.catalog.details(widget.book))['book'] as Json,
      );
      if (!mounted || book.id != widget.book) return;
      final anchor = '${source['href']}#${source['start']}';
      final citation = ReaderCitation(
        book.id,
        anchor,
        source['quote'] as String,
        end: source['end'] as int,
      );
      await showPage<CatalogBook>(
        context,
        ReadingPage(widget.session, book, anchor, citation: citation),
        location: ReaderLocation(['reader', book.id], book.title),
      );
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      opening = false;
    }
  }

  Widget content(bool tv) {
    final page = result;
    final scope = scopes;
    final size = tv ? 25.0 : 17.0;
    void source() => change({...request, 'choice': 'source', 'restart': false});
    if (scope != null) return RecapSetup(request, scope, change);
    if (error != null || page?.message != null) {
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
              if (request['resumeOnly'] != true && error != null) ...[
                action(
                  'Try again',
                  Icons.refresh,
                  () => change(request),
                  tv: tv,
                ),
                if (request['choice'] != 'source')
                  action('Use passages', Icons.menu_book, source, tv: tv),
              ],
              action('Done', Icons.check, widget.onClose, tv: tv),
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
              switch (request['mode']) {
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
            ),
            if (plan?.model != null)
              text('${plan!.recipient} · ${plan!.model}', size, color: muted),
          ],
          if (active != null)
            action(
              'Stop',
              Icons.stop,
              request['choice'] == 'source' ? widget.onClose : source,
              tv: tv,
            ),
        ],
      );
    }
    if (page.mode == 'resume') {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text('Continue your quiz?', tv ? 35 : 24, book: true),
          gap(12),
          StudyMeter(page.results.length, page.questions.length),
          gap(18),
          Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              action(
                'Continue',
                Icons.play_arrow,
                () => change(studyIntent('Resume my quiz.')!),
                tv: tv,
                primary: true,
              ),
              action(
                'New quiz',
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
          text('Showing the original passages', tv ? 34 : 23, book: true),
          gap(12),
          text(
            'This answer didn’t pass WordPerch’s checks. Nothing was saved, and no new request was sent.',
            size,
            color: muted,
          ),
          for (final s in page.sources) ...[
            gap(18),
            text(s['quote'] as String, size, book: true),
            action('Read passage', Icons.menu_book, () => read(s), tv: tv),
          ],
          action('Done', Icons.check, finish, tv: tv),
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
      initial: cursor,
      kept: kept,
      change: change,
      read: read,
      move: (index) {
        cursor = index;
        reset();
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return SingleChildScrollView(
      controller: scroll,
      padding: EdgeInsets.all(tv ? 32 : 16),
      child: StudyMotion(content(tv)),
    );
  }
}
