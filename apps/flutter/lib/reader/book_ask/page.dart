import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/answer_pins.dart';
import '../../data/api.dart';
import '../../data/book_questions.dart';
import '../../data/catalog.dart';
import '../../data/offline/platform_store.dart';
import '../../data/study.dart';
import '../../domain/answer_part.dart';
import '../../domain/reader_citation.dart';
import '../../kit.dart';
import '../../ui/bottom_fade.dart';
import '../../ui/phone_composer.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_page.dart';
import '../speech_prompt.dart';
import '../study/book_intro.dart';
import '../study/models.dart';
import '../study/phone_page.dart';
import '../study/surface.dart';
import 'part_views.dart';
import 'reply.dart';
import 'round.dart';
import 'start.dart';

class BookAskPage extends StatefulWidget {
  const BookAskPage(this.session, this.book, this.draft, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final String? draft;
  @override
  State<BookAskPage> createState() => _BookAskPageState();
}

class _BookAskPageState extends State<BookAskPage> {
  LibrarySession get session => widget.session;
  CatalogBook get book => widget.book;
  late final study = Study(session.api, session.reader.id, book.id);
  late final round = BookRound(
    BookQuestions(session.api, session.reader.id, book.id),
  );
  late final field = TextEditingController(text: widget.draft);
  final scroll = ScrollController();
  AnswerPins? pins;
  bool opening = false, editing = false;
  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> load() async {
    if (session.api.isDisplay) return;
    final store = platformStore();
    if (store == null) return;
    final owner = AnswerPins(
      store,
      session.api.server,
      session.reader.id,
      book.id,
    );
    try {
      await owner.load();
      if (mounted) setState(() => pins = owner);
    } on Object catch (_) {}
  }

  Future<void> pin(AnswerPart p) async {
    if (editing || pins == null) return;
    editing = true;
    try {
      await pins!.toggle(p);
      if (mounted) setState(() {});
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      editing = false;
    }
  }

  @override
  void dispose() {
    round.dispose();
    field.dispose();
    scroll.dispose();
    super.dispose();
  }

  void ask(String prompt) {
    if (prompt.trim().length < 2) return;
    FocusManager.instance.primaryFocus?.unfocus();
    field.clear();
    if (scroll.hasClients) scroll.jumpTo(0);
    unawaited(round.submit(prompt));
  }

  Future<void> read(Json moment) async {
    if (opening) return;
    opening = true;
    final anchor = '${moment["href"]}#${moment["start"]}';
    final citation = ReaderCitation(
      book.id,
      anchor,
      moment['quote'] as String,
      end: moment['end'] as int,
    );
    try {
      await openCitedPassage(context, session, book, citation);
    } finally {
      opening = false;
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: round,
    builder: (context, _) {
      final d = displayOf(context);
      final tv = d.couch;
      final w = context.words;
      final request = round.study;
      final a = round.answer;
      final name = a?.upTo == null
          ? w.studyAsk
          : (d.mobile ? w.studyWhereTitleShort : w.studyWhereTitle)(
              book.title,
              a!.upTo,
            );
      if (request != null) {
        return studyPage(
          context,
          session,
          book,
          w.studyWhereReadingSoFar,
          StudySurface(
            session,
            book.id,
            book.title,
            request,
            onClose: () => Navigator.pop(context),
            recapIntro: StudyBookIntro(session, book),
            onUnserved: round.original,
          ),
          quiet: true,
        );
      }
      final size = tv ? 24.0 : 16.0;
      final phone = d.readerChrome;
      final portrait = d.mobile && !d.short;
      final hint = round.question == null
          ? w.studyAskAbout(book.title)
          : w.studyAskFollowUp;
      final submit = ValueListenableBuilder<TextEditingValue>(
        valueListenable: field,
        builder: (context, value, _) {
          if (value.text.trim().isEmpty) {
            return SpeechPrompt(w.studyAskByVoice, ask, waveform: phone);
          }
          return circle(
            w.studySendQuestion,
            Icons.arrow_upward,
            () => ask(field.text),
            flat: true,
          );
        },
      );
      final models = StudyModels(
        study,
        'ask',
        round.choice,
        round.select,
        inComposer: portrait,
      );
      return studyPage(
        context,
        session,
        book,
        name,
        Column(
          children: [
            Expanded(
              child: BottomFade(
                portrait,
                SingleChildScrollView(
                  controller: scroll,
                  keyboardDismissBehavior:
                      ScrollViewKeyboardDismissBehavior.onDrag,
                  padding: EdgeInsets.symmetric(
                    horizontal: tv
                        ? 90
                        : d.mobile
                        ? 20
                        : 40,
                    vertical: d.short ? 6 : 16,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: tv
                        ? 22
                        : d.short
                        ? 8
                        : 14,
                    children: [
                      if (round.loading) ...[
                        text(
                          round.question!,
                          tv ? 30 : 20,
                          book: true,
                          color: muted,
                        ),
                        Wrap(
                          spacing: 12,
                          runSpacing: 12,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            Semantics(
                              liveRegion: true,
                              child: text(w.studyFindingPassages, size),
                            ),
                            action(
                              w.studyStop,
                              Icons.stop,
                              () {
                                round.stop();
                                toast(context, w.studyAskStopped);
                              },
                              tv: tv,
                              first: tv,
                            ),
                          ],
                        ),
                        const LinearProgressIndicator(),
                      ] else if (round.error != null) ...[
                        Semantics(
                          liveRegion: true,
                          child: text(
                            w.studyAskFailed,
                            tv ? 34 : 23,
                            bold: true,
                          ),
                        ),
                        text(humanError(round.error!), size),
                        Align(
                          alignment: AlignmentDirectional.centerStart,
                          child: action(
                            w.commonTryAgain,
                            Icons.refresh,
                            round.retry,
                            tv: tv,
                          ),
                        ),
                      ] else ...[
                        if (a != null)
                          text(w.studyNextQuestion, tv ? 22 : 14, color: muted),
                        if (!portrait && (!phone || a != null)) models,
                        if (a == null) ...[
                          BookAskStart(session, book, ask),
                          if (phone && !portrait) Align(child: models),
                          if (!tv &&
                              pins != null &&
                              pins!.parts.isNotEmpty) ...[
                            Semantics(
                              header: true,
                              child: text(w.studyPinned, 14, bold: true),
                            ),
                            PinnedViews(pins!, pin),
                          ],
                        ] else
                          BookReply(
                            session,
                            book.id,
                            a,
                            key: ObjectKey(a),
                            read: read,
                            ask: ask,
                            pins: pins,
                            pin: pin,
                            reveal: round.revealed ? null : round.reveal,
                          ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
            if (!tv)
              Padding(
                padding: EdgeInsets.symmetric(
                  horizontal: d.mobile ? 16 : 40,
                  vertical: d.short ? 4 : 12,
                ),
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 720),
                  child: d.mobile
                      ? PhoneComposer(
                          wide: d.short,
                          choice: models,
                          voice: SpeechPrompt(
                            w.studyAskByVoice,
                            ask,
                            inComposer: true,
                          ),
                          field: TextField(
                            controller: field,
                            minLines: 1,
                            maxLines: 5,
                            onSubmitted: ask,
                            keyboardType: TextInputType.multiline,
                            textCapitalization: TextCapitalization.sentences,
                            textInputAction: returnAddsLine
                                ? TextInputAction.newline
                                : TextInputAction.send,
                            style: type(
                              17,
                              color: Tones.of(context).ink,
                              optical: true,
                            ),
                            decoration: composerInput(context, hint),
                          ),
                          action: ValueListenableBuilder(
                            valueListenable: field,
                            builder: (_, value, _) => round.loading
                                ? ComposerAction(
                                    w.studyStop,
                                    Icons.stop_rounded,
                                    round.stop,
                                  )
                                : ComposerAction(
                                    w.studySendQuestion,
                                    Icons.arrow_upward,
                                    value.text.trim().length < 2
                                        ? null
                                        : () => ask(field.text),
                                  ),
                          ),
                        )
                      : TextField(
                          controller: field,
                          autofocus: d.name == 'web',
                          onSubmitted: ask,
                          textInputAction: TextInputAction.send,
                          decoration: InputDecoration(
                            hintText: hint,
                            filled: true,
                            fillColor: phone ? Tones.of(context).raised : null,
                            border: OutlineInputBorder(
                              borderRadius: BorderRadius.circular(26),
                              borderSide: BorderSide.none,
                            ),
                            suffixIcon: submit,
                          ),
                        ),
                ),
              ),
          ],
        ),
      );
    },
  );
}
