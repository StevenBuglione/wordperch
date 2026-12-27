import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/model_usage.dart';
import '../../data/reading_settings.dart';
import '../../data/study.dart';
import '../../domain/reading_models.dart';
import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../intelligence/connect_here.dart';
import '../library_session.dart';
import 'answer_receipt.dart';
import 'book_lines.dart';
import 'comparison.dart';
import 'evidence.dart';
import 'explore.dart';
import 'layout.dart';
import 'models.dart';
import 'narration.dart';
import 'phone_moment.dart';
import 'phone_page.dart';
import 'place.dart';
import 'save.dart';

Map<String, String> _lenses(ReaderStrings w) => {
  'meaning': w.studyLensMeaning,
  'simple': w.studyLensSimple,
  'context': w.studyLensContext,
  'people': w.studyLensPeople,
  'reason': w.studyLensReason,
  'analogy': w.studyLensAnalogy,
  'terms': w.studyLensTerms,
};
Map<String, String> _depths(ReaderStrings w) => {
  'quick': w.studyDepthQuick,
  'standard': w.studyDepthStandard,
  'deep': w.studyDepthDeep,
};

class StudyStory extends StatefulWidget {
  const StudyStory(
    this.study,
    this.session,
    this.title,
    this.page,
    this.request,
    this.plan, {
    required this.place,
    required this.kept,
    required this.change,
    required this.read,
    required this.move,
    super.key,
  });
  final Study study;
  final LibrarySession session;
  final String title;
  final StudyPage page;
  final Json request;
  final StudyPlan? plan;
  final KeptParagraphs kept;
  final StudyPlace place;
  final ValueChanged<Json> change, read;
  final ValueChanged<int> move;
  @override
  State<StudyStory> createState() => _StudyStoryState();
}

class _StudyStoryState extends State<StudyStory> with WidgetsBindingObserver {
  StudyPage get page => widget.page;
  Json get request => widget.request;
  bool _needsAccount = false;
  late final parts = page.blocks.indexed
      .where(
        (e) =>
            explanationKinds.contains(e.$2['kind']) ||
            {'Detail', 'Evidence'}.contains(e.$2['kind']),
      )
      .toList();
  Json sourceOf(Json block) =>
      page.sources[(block['sources'] as List).first as int];
  String line(Json block) => block['kind'] == 'Detail'
      ? sourceOf(block)['quote'] as String
      : block['text'] as String? ?? '';
  late int cursor = widget.place.cursor < parts.length
      ? widget.place.cursor
      : 0;
  final evidence = GlobalKey<EvidenceState>();

  Widget _columns(Widget main, Widget side) =>
      NotificationListener<SizeChangedLayoutNotification>(
        onNotification: (_) {
          if (widget.place.category != 'source') {
            unawaited(evidence.currentState?.reveal());
          }
          return false;
        },
        child: SizeChangedLayoutNotifier(child: StudyColumns(main, side)),
      );

  late final audio = StudyNarration(
    parts.map((e) => line(e.$2)).toList(),
    cursor,
  );
  late ReadingModel? comparison = widget.place.compared?.model;
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    final place = widget.place;
    if (audio.lines.isNotEmpty) {
      final line = audio.lines[cursor], at = place.wordOffset;
      if (at < line.length && validOffsets(line, at, at)) {
        audio.offset = at;
        audio.ended = place.ended;
        audio.paused = place.paused;
        final word = place.word;
        if (word != null && validOffsets(line, word.start, word.end)) {
          audio.word = word;
        }
      }
    }
    if (place.rate != null) audio.rate = place.rate!;
    audio.addListener(update);
    unawaited(loadPreferences());
  }

  Future<void> loadPreferences() async {
    final settings = await ReadingSettings.open(
      widget.study.book,
      reader: widget.study.reader,
    );
    if (!mounted || audio.playing) return;
    audio.voice = settings.voice;
    final rate = settings.rate;
    if (widget.place.rate == null &&
        rate != null &&
        const [.8, 1.0, 1.2, 1.5, 1.8].contains(rate)) {
      setState(() => audio.rate = rate);
    }
  }

  void update() {
    widget.place
      ..wordOffset = audio.offset
      ..word = audio.word
      ..rate = audio.rate
      ..paused = audio.paused
      ..ended = audio.ended;
    if (audio.cursor != cursor) {
      cursor = audio.cursor;
      widget.move(cursor);
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) audio.pause();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    audio.dispose();
    super.dispose();
  }

  String _playbackLabel(ReaderStrings w, bool explanation) {
    if (audio.playing) {
      return explanation ? w.studyPauseExplanation : w.studyPauseRecap;
    }
    if (audio.ended) {
      return explanation ? w.studyReplayExplanation : w.studyReplayRecap;
    }
    if (audio.interrupted) {
      return explanation ? w.studyRetryExplanation : w.studyRetryRecap;
    }
    if (audio.paused) {
      return explanation ? w.studyResumeExplanation : w.studyResumeRecap;
    }
    return explanation ? w.studyListenExplanation : w.studyListenRecap;
  }

  void read(Json source) {
    audio.pause();
    widget.read(source);
  }

  void change(Json next) {
    audio.pause();
    widget.change(next);
  }

  Future<void> explore(String prompt) {
    audio.pause();
    return exploreQuestion(context, widget.session, widget.study.book, prompt);
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final phone = d.readerChrome;
    final w = context.words;
    final tv = d.couch, explain = request['mode'] == 'explain';
    final inBook = !explain && studyShowsBook(context);
    final plan = widget.plan;
    final selected = comparison;
    if (selected != null && plan != null) {
      return Comparison(
        widget.study,
        request,
        plan,
        page,
        selected,
        widget.kept,
        widget.place,
        read,
        () {
          widget.place
            ..compared = null
            ..first = 0
            ..second = 0;
          setState(() => comparison = null);
          widget.move(cursor);
        },
      );
    }
    final lens = request['lens'] as String? ?? 'meaning';
    final prompt = page.blocks
        .where((b) => b['kind'] == 'Question')
        .firstOrNull;
    if (parts.isEmpty) {
      return text(
        context.words.clientNoPassagesAvailable,
        tv ? 26 : 18,
        phone: PhoneText.body,
      );
    }
    return ListenableBuilder(
      listenable: audio,
      builder: (c, _) {
        final (i, block) = parts[cursor];
        final detail = block['kind'] == 'Detail', source = sourceOf(block);
        final value = audio.lines[cursor];
        final label = detail
            ? w.studyStatusDetail
            : block['ai'] == true
            ? (explain ? w.studyStatusAiExplanation : w.studyStatusAiRecap)
            : explain
            ? w.studyStatusSource
            : w.studyFromYourReading;
        final serif = block['ai'] != true || !displayOf(context).mobile;
        final mark = audio.word;
        final scope = inBook
            ? _scope(w, request, page.upTo, compact: true)
            : '';
        final origin = scope.isEmpty
            ? label
            : detail || block['ai'] == true
            ? '$scope · $label'
            : scope;
        final paragraph = mark != null
            ? Text.rich(
                TextSpan(
                  children: [
                    TextSpan(text: value.substring(0, mark.start)),
                    TextSpan(
                      text: value.substring(mark.start, mark.end),
                      style: TextStyle(color: Tones.of(context).accent),
                    ),
                    TextSpan(text: value.substring(mark.end)),
                  ],
                ),
                style: type(
                  tv
                      ? 32
                      : inBook && value.length > 210
                      ? onPhone(context, 17, 19)
                      : phone && !explain && value.length <= 210
                      ? onPhone(context, 22, 26)
                      : onPhone(context, 20, 21),
                  book: serif,
                  color: Tones.of(context).ink,
                  height: 1.36,
                ),
              )
            : detail
            ? QuotedLine(value, block['text'] as String, detail: true)
            : Semantics(
                liveRegion: true,
                child: text(
                  value,
                  tv
                      ? 32
                      : value.length > 210
                      ? 19
                      : explain
                      ? 22
                      : 26,
                  phone: value.length > 210
                      ? PhoneText.body
                      : explain
                      ? PhoneText.lead
                      : PhoneText.heading,
                  book: serif,
                  height: 1.36,
                ),
              );
        final models = StudyModels(
          widget.study,
          page.mode,
          page.generated ? request['choice'] as String? : 'source',
          (id) => change({...request, 'choice': id}),
          needsAccount: (now) {
            if (mounted && now != _needsAccount) {
              setState(() => _needsAccount = now);
            }
          },
          key: const ValueKey('model'),
          original: page.generated ? plan : null,
          highlight:
              !tv && explain && request['noteId'] != null && lens == 'meaning',
          compare: (m) {
            audio.pause();
            setState(() => comparison = m);
            widget.move(cursor);
          },
        );
        return _columns(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (explain)
                Options(
                  _lenses(w),
                  lens,
                  (s) => change({...request, 'lens': s}),
                  semantics: {'context': w.studyLensContextLabel},
                )
              else ...[
                if (inBook)
                  StudyHeading(w.studyRecap)
                else if (d.short)
                  Row(
                    spacing: 12,
                    children: [
                      Expanded(
                        child: text(
                          widget.title,
                          22,
                          label: true,
                          lines: 1,
                          phone: PhoneText.lead,
                        ),
                      ),
                      Flexible(
                        child: text(
                          _scope(w, request, page.upTo),
                          15,
                          color: muted,
                          lines: 1,
                        ),
                      ),
                    ],
                  )
                else ...[
                  text(
                    _scope(w, request, page.upTo),
                    tv ? 22 : 15,
                    color: muted,
                  ),
                  gap(6),
                  text(
                    widget.title,
                    tv ? 44 : 31,
                    label: true,
                    phone: PhoneText.title,
                  ),
                ],
                gap(d.short ? 6 : 12),
                if (phone)
                  StudyChoice(
                    {
                      'quick': w.studyRecapBrief,
                      'standard': w.studyDepthStandard,
                      'deep': w.studyRecapDetailed,
                    },
                    request['depth'] as String? ?? 'standard',
                    (s) => change({...request, 'depth': s}),
                  )
                else
                  Options(
                    _depths(w),
                    request['depth'] as String? ?? 'standard',
                    (s) => change({...request, 'depth': s}),
                  ),
              ],
              gap(phone ? 6 : 16),
              Row(
                children: [
                  Expanded(
                    child: Semantics(
                      liveRegion: true,
                      child: text(
                        origin,
                        tv ? 22 : 15,
                        bold: true,
                        color: muted,
                      ),
                    ),
                  ),
                  if (phone)
                    Flexible(
                      child: inBook
                          ? Align(
                              alignment: AlignmentDirectional.centerEnd,
                              child: models,
                            )
                          : models,
                    ),
                  if (!tv &&
                      !widget.study.api.isDisplay &&
                      plan != null &&
                      parts.any((p) => p.$2['ai'] == true))
                    circle(
                      context.words.studyAboutAnswer,
                      Icons.info_outline,
                      () {
                        audio.pause();
                        unawaited(
                          showSpokenDialog<void>(
                            context: context,
                            builder: (_) => AnswerReceipt(
                              ModelUsage(widget.study.api, widget.study.reader),
                              plan.operation,
                            ),
                          ),
                        );
                      },
                      flat: true,
                    ),
                ],
              ),
              if (!phone) models,
              if (_needsAccount)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 12),
                  child: NeedsAccount(
                    widget.session,
                    w.studyAskBookWords,
                    connected: () => change({...request}..remove('choice')),
                    size: tv ? 23 : 16,
                  ),
                ),
              if (phone)
                PhoneMoment(audio, _playbackLabel(w, explain), paragraph)
              else ...[
                if (parts.length > 1) ...[
                  StudyMeter(cursor + 1, parts.length),
                  gap(15),
                ],
                StudyMotion(key: ValueKey(cursor), paragraph),
                gap(14),
                Wrap(
                  crossAxisAlignment: WrapCrossAlignment.center,
                  spacing: tv ? 14 : 6,
                  runSpacing: 8,
                  children: [
                    if (parts.length > 1)
                      IconButton(
                        tooltip: context.words.studyPreviousMoment,
                        iconSize: tv ? 38 : null,
                        onPressed: cursor > 0
                            ? () => audio.move(cursor - 1)
                            : null,
                        icon: const WpGlyph(Icons.skip_previous_rounded),
                      ),
                    circle(
                      _playbackLabel(context.words, explain),
                      audio.playing
                          ? Icons.pause_rounded
                          : Icons.play_arrow_rounded,
                      audio.toggle,
                      primary: true,
                      size: tv ? 76 : 48,
                      first: tv,
                    ),
                    if (parts.length > 1)
                      IconButton(
                        tooltip: context.words.studyNextMoment,
                        iconSize: tv ? 38 : null,
                        onPressed: cursor + 1 < parts.length
                            ? () => audio.move(cursor + 1)
                            : null,
                        icon: const WpGlyph(Icons.skip_next_rounded),
                      ),
                    action(
                      audio.rate == 1
                          ? '1×'
                          : context.words.figures('${audio.rate}×'),
                      null,
                      audio.cycle,
                      flat: true,
                      tv: tv,
                    ),
                  ],
                ),
              ],
              if (audio.interrupted)
                text(
                  context.words.studyNarrationStopped,
                  tv ? 22 : 15,
                  color: muted,
                ),
              if (!inBook ||
                  (plan != null && plan.supportsSaving && page.canSave(i))) ...[
                gap(phone ? 8 : 14),
                Align(
                  alignment: phone
                      ? Alignment.center
                      : AlignmentDirectional.centerStart,
                  child: Wrap(
                    alignment: phone
                        ? WrapAlignment.center
                        : WrapAlignment.start,
                    spacing: 10,
                    runSpacing: 10,
                    children: [
                      if (plan != null &&
                          plan.supportsSaving &&
                          page.canSave(i)) ...[
                        ParagraphSave(
                          widget.study,
                          plan,
                          i,
                          'note',
                          explain ? w.studySaveExplanation : w.studySaveMoment,
                          widget.kept,
                          key: ValueKey('note$i'),
                        ),
                        if (explain)
                          ParagraphSave(
                            widget.study,
                            plan,
                            i,
                            'card',
                            w.studyMakeFlashcard,
                            widget.kept,
                            key: ValueKey('card$i'),
                          ),
                      ],
                    ],
                  ),
                ),
              ],
              if (page.withheld > 0)
                text(
                  w.studyLeftOut(page.withheld, page.withheld),
                  tv ? 21 : 14,
                  color: muted,
                  phone: PhoneText.second,
                ),
            ],
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Evidence(
                page,
                source,
                read,
                widget.place,
                key: evidence,
                shownQuote: phone && !detail ? value : null,
              ),
              if (prompt != null) ...[
                gap(18),
                text(context.words.studyThinkAbout, tv ? 22 : 15, color: muted),
                gap(8),
                text(
                  context.words.asking(prompt['text'] as String? ?? ''),
                  tv ? 28 : 19,
                  book: !displayOf(context).mobile,
                  phone: PhoneText.body,
                ),
                if (prompt['ai'] == true)
                  action(
                    context.words.studyExploreQuestion,
                    Icons.chat_outlined,
                    () => explore(prompt['text'] as String),
                    tv: tv,
                  ),
              ],
            ],
          ),
        );
      },
    );
  }

  String _scope(ReaderStrings w, Json r, int? end, {bool compact = false}) {
    final chapter = r['chapter'],
        person = r['person'],
        from = r['from'] as int?;
    return [
      if (from != null)
        end != null && end > from
            ? w.studySinceLastReadChapters(from, end)
            : w.libraryHomeSinceLastRead
      else if (chapter != null)
        w.studyChapter(chapter)
      else if (compact && end != null)
        w.tvReaderUpToChapter(end)
      else if (!compact && person == null)
        w.studyPreviouslyIn,
      ?person,
    ].join(' · ');
  }
}
