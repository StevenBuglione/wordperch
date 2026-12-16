import 'i18n/language.dart';
import 'voice/talk.dart';
import 'chat/reader_pane.dart';
import '../domain/reading_question.dart';
import '../domain/reader_citation.dart';
import 'chapter_end.dart';
import 'tv_places.dart';
import 'device_style.dart';
import 'listen_view.dart';
import 'word_sheet.dart';
import 'book_search.dart';
import 'printed_reader.dart';
import 'places.dart';
import '../data/bookmarks.dart';
import 'note_handoff.dart';
import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../data/catalog.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import 'annotation_editor.dart';
import 'display_options.dart';
import 'components.dart';
import 'library_session.dart';
import 'page_body.dart';
import 'reading_session.dart';
import 'reading_tools.dart';

class ReadingPage extends StatefulWidget {
  const ReadingPage(
    this.session,
    this.book,
    this.href, {
    this.citation,
    this.startListening = false,
    super.key,
  });
  final ReaderCitation? citation;
  final bool startListening;
  final LibrarySession session;
  final CatalogBook book;
  final String? href;
  @override
  State<ReadingPage> createState() => _ReadingPage();
}

class _ReadingPage extends State<ReadingPage> with WidgetsBindingObserver {
  late final Places places;
  final askHost = GlobalKey<ReaderAskHostState>();
  ReadingSession? reader;
  late Future<ReadingSession> opened;
  late final talkAccount = voiceAccount(widget.session);
  TvPlaces? tvPlaces;
  bool busy = false;
  @override
  void initState() {
    super.initState();
    places = Places(Bookmarks(widget.session.api, widget.book.id));
    WidgetsBinding.instance.addObserver(this);
    if (!widget.session.offline && !widget.session.api.isDisplay) {
      unawaited(widget.session.alerts.opened(widget.book.title));
    }
    opened = open();
  }

  Future<ReadingSession> open() async {
    final r = await ReadingSession.open(
      widget.session.api,
      widget.session.reader.id,
      widget.book.id,
      widget.href,
      annotations: widget.session.notes,
      book: widget.book,
      downloads: widget.session.downloads,
      offline: widget.session.offline,
    );
    // A one-off Listen request opens paused. Only the reader's mode
    // control changes the saved default for this book.
    if (widget.startListening && !r.original) {
      r.focus = false;
      r.listening = true;
    }
    if (mounted) {
      if (widget.session.api.isDisplay &&
          widget.citation != null &&
          !r.markCitation(widget.citation!)) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            toast(context, context.words.tvReaderCitationChanged);
          }
        });
      }
      r.connectFonts(widget.session.fonts);
      r.openAnother = (book) => close(next: book);
      bool active() =>
          mounted && !busy && ModalRoute.of(context)?.isCurrent == true;
      widget.session.tv?.attach(r, active);
      if (widget.session.api.isDisplay) {
        tvPlaces = TvPlaces(r, active, () => offerFurther(context, r));
      }
      setState(() => reader = r);
    } else {
      r.dispose();
    }
    return r;
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) {
      reader?.pause();
      if (!busy) unawaited(reader?.save().catchError((Object _) => false));
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    widget.session.alerts.reading = false;
    tvPlaces?.dispose();
    widget.session.tv?.detach(reader);
    places.dispose();
    reader?.dispose();
    super.dispose();
  }

  Future<void> close({CatalogBook? next}) async {
    if (busy) return;
    final r = reader;
    if (r == null) {
      Navigator.pop(context);
      return;
    }
    r.stopVoice?.call();
    r.pause();
    setState(() => busy = true);
    try {
      if (!await r.save()) {
        if (!mounted) return;
        final decision = await showDialog<bool>(
          context: context,
          builder: (c) => AlertDialog(
            title: Text(context.words.clientYourPlaceChanged),
            content: Text(
              context.words.clientAnotherDeviceSavedADifferentPlaceWhich,
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(c, false),
                child: Text(context.words.clientOtherDevice),
              ),
              TextButton(
                onPressed: () => Navigator.pop(c, true),
                child: Text(context.words.clientThisDevice),
              ),
            ],
          ),
        );
        if (!mounted || decision == null) return;
        if (decision) {
          r.journal.acceptRevision();
          if (!await r.save()) {
            if (mounted) {
              toast(context, context.words.clientYourPlaceChangedAgain);
            }
            return;
          }
        }
      }
      if (mounted) Navigator.pop(context, next);
    } catch (e) {
      if (!mounted) return;
      final leave = await showDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(context.words.clientCouldnTSaveThisPlace),
          content: Text(humanError(e)),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(context.words.studyKeepReading),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(context.words.clientLeaveWithoutSaving),
            ),
          ],
        ),
      );
      if (mounted && leave == true) Navigator.pop(context);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> load(int section, int offset) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await reader!.load(section, offset);
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  bool marking = false;
  Future<void> highlight(ReadRange range) async {
    final r = reader;
    if (r == null || marking || widget.session.api.isDisplay) return;
    if (r.markup?.overlap(range.start, range.end) != null) return note(range);
    marking = true;
    r.pause();
    try {
      var end = range.end.clamp(range.start, range.start + 4000);
      if (!validOffsets(r.text, range.start, end)) end--;
      if (end <= range.start || !validOffsets(r.text, range.start, end)) return;
      await r.notes.create(
        widget.book.id,
        href: r.href,
        text: r.text,
        start: range.start,
        end: end,
        chapter: r.chapter(r.href),
        body: '',
      );
      if (mounted) {
        toast(context, context.words.readerOriginalHighlighted);
        await r.refreshMarks();
      }
    } catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      marking = false;
    }
  }

  Future<void> note(ReadRange range, {bool speak = false}) async {
    final r = reader!..pause();
    if (widget.session.api.isDisplay) {
      await handOff(
        context,
        widget.session.notebook,
        widget.book.id,
        r.href,
        r.section + 1,
        range.start,
        r.text.substring(range.start, range.end),
        speak: speak,
      );
      return;
    }
    final existing = r.markup?.overlap(range.start, range.end);
    final saved = await showPage<bool>(
      context,
      AnnotationEditor(
        widget.session.notes,
        original: existing,
        passage: existing != null
            ? null
            : (
                book: widget.book.id,
                href: r.href,
                text: r.text,
                start: range.start,
                end: range.end,
                chapter: r.section + 1,
              ),
      ),
    );
    if (mounted && saved == true) await r.refreshMarks();
  }

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.dark,
    child: Theme(data: readerTheme(Tones.dark), child: _body(context)),
  );
  Widget _body(BuildContext context) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (popped, _) {
      if (!popped && !(askHost.currentState?.dismiss() ?? false)) {
        final observer = ReaderNavigation.of(context);
        final finishing = close();
        observer?.deferClose(finishing);
      }
    },
    child: Scaffold(
      resizeToAvoidBottomInset:
          false, // Only Ask moves for the keyboard. Keep the book paginated.
      backgroundColor: Colors.black,
      body: ReaderAskHost(
        widget.session,
        widget.book,
        key: askHost,
        child: Stack(
          fit: StackFit.expand,
          children: [
            Pending(
              opened,
              (r) => ListenableBuilder(
                listenable: r,
                builder: (c, _) {
                  final d = displayOf(c);
                  final canAsk =
                      widget.session.reader.canAsk && !widget.session.offline;
                  void ask() {
                    r.pause();
                    askFromReading(c, widget.session, widget.book);
                  }

                  if (r.listening) {
                    return SafeArea(
                      child: ListenView(
                        r,
                        widget.book.title,
                        close,
                        () => ReadingTools(
                          widget.session,
                          widget.book,
                          r,
                        ).mode(context),
                      ),
                    );
                  }
                  if (r.original) {
                    return SafeArea(
                      child: PrintedReader(
                        r,
                        widget.session,
                        widget.book,
                        places,
                        close,
                      ),
                    );
                  }
                  return CallbackShortcuts(
                    bindings: {
                      const SingleActivator(LogicalKeyboardKey.escape): () {
                        if (!(askHost.currentState?.dismiss() ?? false)) {
                          close();
                        }
                      },
                      if (d.couch && r.playing) ...{
                        const SingleActivator(LogicalKeyboardKey.select):
                            r.pause,
                        const SingleActivator(LogicalKeyboardKey.enter):
                            r.pause,
                      },
                      if (r.focus)
                        const SingleActivator(
                          LogicalKeyboardKey.mediaPlayPause,
                        ): r.toggle,
                      if (r.focus)
                        const SingleActivator(LogicalKeyboardKey.space):
                            r.toggle,
                    },
                    child: Focus(
                      autofocus: !d.couch || r.focus,
                      child: ColoredBox(
                        color: pageColor(r),
                        child: SafeArea(
                          child: Column(
                            children: [
                              if (!r.playing)
                                Padding(
                                  padding: const EdgeInsets.fromLTRB(
                                    12,
                                    6,
                                    12,
                                    12,
                                  ),
                                  child: Row(
                                    children: [
                                      circle(
                                        context.words.clientCloseBook,
                                        Icons.close,
                                        close,
                                        tint: pageInk(r),
                                      ),
                                      gap(10),
                                      Expanded(
                                        child: text(
                                          widget.book.title,
                                          d.couch ? 25 : 17,
                                          bold: true,
                                          color: pageInk(r),
                                          lines: 1,
                                          align: TextAlign.center,
                                        ),
                                      ),
                                      gap(10),
                                      if (canAsk && !r.focus && !d.couch)
                                        circle(
                                          context.words.appTabAsk,
                                          Icons.mic_none_rounded,
                                          ask,
                                          tint: pageInk(r),
                                        ),
                                      if (canAsk && !r.focus && !d.couch)
                                        FutureBuilder<String?>(
                                          future: talkAccount,
                                          builder: (context, snapshot) {
                                            final account = snapshot.data;
                                            if (account == null) {
                                              return const SizedBox.shrink();
                                            }
                                            return circle(
                                              context.words.readerTalk,
                                              Icons.graphic_eq_rounded,
                                              () => talkHere(
                                                context,
                                                widget.session,
                                                r,
                                                widget.book.id,
                                                widget.book.title,
                                                account,
                                              ),
                                              tint: pageInk(r),
                                            );
                                          },
                                        ),
                                      circle(
                                        context.words.clientFindInBook,
                                        Icons.search,
                                        () => findInBook(
                                          context,
                                          r,
                                          widget.book.id,
                                        ),
                                        tint: pageInk(r),
                                      ),
                                      BookmarkButton(places, r),
                                      circle(
                                        context.words.libraryBookChapters,
                                        Icons.format_list_numbered,
                                        () => chapters(
                                          context,
                                          r,
                                          places,
                                          load,
                                          offline: widget.session.offline,
                                        ),
                                        tint: pageInk(r),
                                      ),
                                    ],
                                  ),
                                ),
                              if (busy) const LinearProgressIndicator(),
                              Expanded(
                                child: PageBody(
                                  r,
                                  note,
                                  load,
                                  speak: widget.session.api.isDisplay
                                      ? (range) => note(range, speak: true)
                                      : null,
                                  end: ChapterEnd(
                                    widget.session,
                                    widget.book,
                                    r,
                                    key: ValueKey(r.href),
                                  ),
                                  highlight: widget.session.api.isDisplay
                                      ? null
                                      : highlight,
                                  ask:
                                      canAsk &&
                                          !d.couch &&
                                          !widget.session.api.isDisplay
                                      ? (quote, explain) {
                                          r.pause();
                                          askHost.currentState?.open(
                                            ReadingQuestion(
                                              chapter: r.chapter(r.href),
                                              quote: quote,
                                              explain: explain,
                                            ),
                                          );
                                        }
                                      : null,
                                  lookup: widget.session.api.isDisplay
                                      ? null
                                      : (word) => showWord(
                                          c,
                                          r,
                                          widget.session,
                                          widget.book,
                                          word,
                                          note,
                                        ),
                                ),
                              ),
                              if (!r.playing)
                                ReadingTools(widget.session, widget.book, r),
                              LinearProgressIndicator(
                                semanticsLabel:
                                    context.words.clientChapterProgress,
                                value: r.fraction,
                                color: r.prefs.lineColor,
                                minHeight: d.couch ? 4 : 2.5,
                                backgroundColor: glass,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
              retry: () => setState(() {
                opened = open();
              }),
            ),
            if (reader == null)
              Positioned(
                top: 6,
                left: 12,
                child: SafeArea(
                  child: circle(
                    context.words.clientCloseBook,
                    Icons.close,
                    close,
                  ),
                ),
              ),
          ],
        ),
      ),
    ),
  );
}
