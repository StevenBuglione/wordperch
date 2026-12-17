import 'explore.dart';
import '../i18n/language.dart';
import '../../data/highlight_routes.dart';
import '../../data/computer_links.dart';
import 'highlight_review.dart';
import '../intelligence/accounts.dart';
import '../../domain/text_anchor.dart';
import 'place.dart';
import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/reading_settings.dart';
import '../../data/study.dart';
import '../../domain/reading_models.dart';
import '../../kit.dart';
import '../components.dart';
import '../library_session.dart';
import 'comparison.dart';
import 'answer_receipt.dart';
import '../../data/model_usage.dart';
import 'evidence.dart';
import 'layout.dart';
import 'models.dart';
import 'narration.dart';
import 'save.dart';

const _lenses = {
  'meaning': 'Meaning',
  'simple': 'Simplify',
  'context': 'Earlier',
  'people': 'Motives',
  'reason': 'Reasoning',
  'analogy': 'Imagery',
  'terms': 'Terms',
};
const _depths = {'quick': 'Quick', 'standard': 'Story', 'deep': 'Deep'};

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

  // The model selector resolves asynchronously above the citation. Its height
  // can change even when the viewport stays the same after a rotation.
  Widget _columns(Widget main, Widget side) =>
      NotificationListener<SizeChangedLayoutNotification>(
        onNotification: (_) {
          if (widget.place.category != 'source') {
            evidence.currentState?.reveal();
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
    loadPreferences();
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

  List<Choice>? options;
  PersonalModel? account;
  bool completedSample = false;
  Future<void> settings() async {
    audio.pause();
    await showPage<void>(context, IntelligenceAccounts(widget.session));
    if (mounted) {
      setState(() {
        modelRevision++;
      });
    }
  }

  int modelRevision = 0;

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, explain = request['mode'] == 'explain';
    final plan = widget.plan;
    final restored = widget.place.highlight;
    if (!tv &&
        !widget.study.api.isDisplay &&
        explain &&
        request['noteId'] != null &&
        page.sources.isNotEmpty &&
        (options != null || account != null || restored != null)) {
      return HighlightReview(
        widget.study,
        request['noteId'] as String,
        page.sources.last,
        widget.kept,
        choices: options ?? const [],
        account: account,
        restored: restored,
        read: (answer) {
          widget.place.highlight = answer?.forReturn();
          read(page.sources.last);
        },
        reset: () => widget.move(cursor),
        settings: settings,
        close: (attempted) {
          setState(() {
            completedSample =
                attempted &&
                account == null &&
                restored?.modelId?.startsWith('passage-plan:') != true;
            options = null;
            account = null;
            widget.place.highlight = null;
          });
          widget.move(cursor);
        },
      );
    }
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
      return text(context.words.clientNoPassagesAvailable, tv ? 26 : 18);
    }
    return ListenableBuilder(
      listenable: audio,
      builder: (c, _) {
        final (i, block) = parts[cursor];
        final detail = block['kind'] == 'Detail', source = sourceOf(block);
        final value = audio.lines[cursor];
        final label = detail
            ? 'AI-selected detail'
            : block['ai'] == true
            ? (explain ? 'AI explanation' : 'AI recap')
            : explain
            ? 'Source passage'
            : 'From your reading';
        final mark = audio.word;
        return _columns(
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (explain)
                Options(
                  _lenses,
                  lens,
                  (s) => change({...request, 'lens': s}),
                  semantics: const {'context': 'Explain earlier context'},
                )
              else ...[
                text(_scope(request, page.upTo), tv ? 22 : 15, color: muted),
                gap(6),
                text(widget.title, tv ? 44 : 31, book: true),
                gap(12),
                Options(
                  _depths,
                  request['depth'] as String? ?? 'standard',
                  (s) => change({...request, 'depth': s}),
                ),
              ],
              gap(16),
              Row(
                children: [
                  Expanded(
                    child: Semantics(
                      liveRegion: true,
                      child: text(
                        label,
                        tv ? 22 : 15,
                        bold: true,
                        color: muted,
                      ),
                    ),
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
                        showDialog<void>(
                          context: context,
                          builder: (_) => AnswerReceipt(
                            ModelUsage(widget.study.api, widget.study.reader),
                            plan.operation,
                          ),
                        );
                      },
                      flat: true,
                    ),
                ],
              ),
              StudyModels(
                widget.study,
                page.mode,
                request['choice'] as String?,
                (id) => change({...request, 'choice': id}),
                key: ValueKey(('model', modelRevision)),
                original: page.generated ? plan : null,
                quote: page.sources.lastOrNull?['quote'] as String?,
                setup: plan == null ? null : settings,
                onHighlight: (v) {
                  audio.pause();
                  setState(() => options = v);
                  widget.move(cursor);
                },
                onPersonal: (v) {
                  audio.pause();
                  setState(() => account = v);
                  widget.move(cursor);
                },
                highlight:
                    !tv &&
                    !completedSample &&
                    explain &&
                    request['noteId'] != null &&
                    lens == 'meaning',
                compare: (m) {
                  audio.pause();
                  setState(() => comparison = m);
                  widget.move(cursor);
                },
              ),
              if (parts.length > 1) ...[
                StudyMeter(cursor + 1, parts.length),
                gap(15),
              ],
              StudyMotion(
                key: ValueKey(cursor),
                mark != null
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
                          tv ? 32 : 21,
                          book: true,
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
                          book: true,
                          height: 1.36,
                        ),
                      ),
              ),
              gap(14),
              Wrap(
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: 6,
                runSpacing: 8,
                children: [
                  if (parts.length > 1)
                    IconButton(
                      tooltip: context.words.studyPreviousMoment,
                      onPressed: cursor > 0
                          ? () => audio.move(cursor - 1)
                          : null,
                      icon: const Icon(Icons.skip_previous_rounded),
                    ),
                  circle(
                    _playbackLabel(context.words, explain),
                    audio.playing
                        ? Icons.pause_rounded
                        : Icons.play_arrow_rounded,
                    audio.toggle,
                    primary: true,
                    size: tv ? 66 : 48,
                  ),
                  if (parts.length > 1)
                    IconButton(
                      tooltip: context.words.studyNextMoment,
                      onPressed: cursor + 1 < parts.length
                          ? () => audio.move(cursor + 1)
                          : null,
                      icon: const Icon(Icons.skip_next_rounded),
                    ),
                  action(
                    audio.rate == 1 ? '1×' : '${audio.rate}×',
                    null,
                    audio.cycle,
                    flat: true,
                    tv: tv,
                  ),
                ],
              ),
              if (audio.interrupted)
                text(
                  context.words.studyNarrationStopped,
                  tv ? 22 : 15,
                  color: muted,
                ),
              gap(14),
              Wrap(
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
                      explain ? 'Save explanation' : 'Save moment',
                      widget.kept,
                      key: ValueKey('note$i'),
                    ),
                    if (explain)
                      ParagraphSave(
                        widget.study,
                        plan,
                        i,
                        'card',
                        'Make flashcard',
                        widget.kept,
                        key: ValueKey('card$i'),
                      ),
                  ],
                  action(
                    explain
                        ? context.words.studyTestMyself
                        : context.words.studyQuizMe,
                    Icons.quiz_outlined,
                    () => change({
                      'mode': 'quiz',
                      'chapter': ?request['chapter'],
                      'count': explain || request['chapter'] != null ? 3 : 5,
                      'noteId': ?request['noteId'],
                    }),
                    tv: tv,
                  ),
                ],
              ),
              if (page.withheld > 0)
                text(
                  '${page.withheld} unsupported lines left out.',
                  tv ? 21 : 14,
                  color: muted,
                ),
            ],
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Evidence(page, source, read, widget.place, key: evidence),
              if (prompt != null) ...[
                gap(18),
                text(context.words.studyThinkAbout, tv ? 22 : 15, color: muted),
                gap(8),
                text(prompt['text'] as String? ?? '', tv ? 28 : 19, book: true),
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

  String _scope(Json r, int? end) {
    final chapter = r['chapter'],
        person = r['person'],
        from = r['from'] as int?;
    return [
      if (from != null)
        'Since you last read${end != null && end > from ? ' · Chapters $from–$end' : ''}'
      else if (chapter != null)
        'Chapter $chapter'
      else if (person == null)
        'Previously in',
      ?person,
    ].join(' · ');
  }
}
