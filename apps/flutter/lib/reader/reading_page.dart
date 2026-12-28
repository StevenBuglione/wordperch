import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/bookmarks.dart';
import '../data/catalog.dart';
import '../data/diagnostics/reports.dart';
import '../data/notes.dart';
import '../data/reading_settings.dart';
import '../data/voice_agents.dart';
import '../domain/reader_citation.dart';
import '../domain/reading_question.dart';
import '../domain/screen_rest.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import '../speech/dictation.dart';
import '../ui/ground.dart';
import '../ui/leave_page.dart';
import '../ui/spoken_barrier.dart';
import 'annotation_editor.dart';
import 'awake.dart';
import 'book_search.dart';
import 'carried_place.dart';
import 'chapter_end.dart';
import 'chapter_name.dart';
import 'chapter_reading.dart';
import 'chat/parked_question.dart';
import 'chat/reader_pane.dart';
import 'climb.dart';
import 'components.dart';
import 'composer/book_chat.dart';
import 'composer/hub.dart';
import 'composer/open_book.dart';
import 'composer/switch.dart';
import 'corners/host.dart';
import 'corners/room.dart';
import 'couch/music.dart';
import 'device_style.dart';
import 'finished_book.dart';
import 'focus/next.dart';
import 'focus/turn_stage.dart';
import 'focus/turns.dart';
import 'grown_from.dart';
import 'guest/guest.dart';
import 'held_book.dart';
import 'i18n/language.dart';
import 'library_offer.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_view.dart';
import 'live/talk.dart' show TalkReason;
import 'lock/scope.dart';
import 'mode_transition.dart';
import 'music/dock.dart';
import 'music/reading_music.dart';
import 'note_handoff.dart';
import 'notes/writing.dart';
import 'other_copy_place.dart';
import 'over_reader.dart';
import 'page_body.dart';
import 'page_controls.dart';
import 'page_heading.dart';
import 'page_room.dart';
import 'pages_ready.dart';
import 'past_chapter.dart';
import 'places.dart';
import 'player_pull.dart';
import 'plugins/views.dart';
import 'previously/page.dart';
import 'printed_reader.dart';
import 'quiet/desk.dart';
import 'quiet/under.dart';
import 'reading_dock.dart';
import 'reading_frame.dart';
import 'reading_index.dart';
import 'reading_lift.dart';
import 'reading_session.dart';
import 'reading_spot.dart';
import 'reading_still.dart';
import 'reading_tools.dart';
import 'returning/desk.dart';
import 'returning/over.dart';
import 'returning/talk.dart';
import 'sound_host.dart';
import 'sound_room.dart';
import 'themes/air.dart';
import 'tv/book.dart';
import 'tv/contents.dart';
import 'tv/desk.dart';
import 'tv/ends.dart';
import 'tv/more.dart';
import 'tv/print.dart';
import 'tv/shown_card.dart';
import 'tv/themes.dart';
import 'tv/two_places.dart';
import 'tv_controls.dart';
import 'tv_places.dart';
import 'two_places.dart';
import 'unsent_place.dart';
import 'voice/deeds.dart';
import 'voice/reader_hands.dart';
import 'voice/talk.dart';
import 'wide/room.dart';
import 'wide/talk.dart';
import 'word_sheet.dart';
import 'words_ahead.dart';
import 'xray.dart';

Future<CatalogBook?> openCitedPassage(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  ReaderCitation citation, {
  VoidCallback? covered,
}) {
  final page = ReadingPage(session, book, citation.anchor, citation: citation);
  final location = ReaderLocation(['reader', book.id], book.title);
  final device = displayOf(context);
  if (!device.mobile) {
    covered?.call();
    return showPage<CatalogBook>(context, page, location: location);
  }
  return Navigator.of(context, rootNavigator: true).push(
    ReaderRoute<CatalogBook>(
      builder: (_) => page,
      settings: RouteSettings(arguments: location),
      listening: false,
      mobile: true,
      linkedPassage: true,
      expanded: covered,
      reduced: MediaQuery.disableAnimationsOf(context),
    ),
  );
}

class ReadingPage extends StatefulWidget {
  const ReadingPage(
    this.session,
    this.book,
    this.href, {
    this.resume,
    this.arrival,
    this.minimize,
    this.onReturn,
    this.person,
    this.citation,
    this.about,
    this.notebook,
    this.look,
    this.then,
    this.startListening = false,
    this.speaks = false,
    this.from,
    this.recalls = false,
    this.move,
    super.key,
  });
  final ListenController? resume;
  final ReadingLaunch? arrival;
  final ValueChanged<ListenController>? minimize;
  final ValueChanged<ReadingSpot?>? onReturn;
  final VoidCallback? about, notebook;
  final ValueChanged<OverReader>? look;
  final ValueChanged<VoidCallback>? then;
  final String? person;
  final ReaderCitation? citation;
  final bool startListening, speaks, recalls;
  final ReaderPlace? from;
  final HeldMove? move;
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
  bool mobilePace = false;
  ReadingSpot? get openingSpot {
    final arrival = widget.arrival;
    if (arrival != null) return arrival.spot;
    if (widget.href != null ||
        widget.citation != null ||
        widget.person != null ||
        widget.resume != null ||
        widget.startListening ||
        widget.book.loan != null) {
      return null;
    }
    final spot = widget.session.readingSpot.value;
    final way = widget.move?.way;
    return spot?.book.id == widget.book.id &&
            spot?.ready != null &&
            (way == null || way == spot?.way)
        ? spot
        : null;
  }

  late Future<ReadingSession> opened;
  bool transferred = false;
  ListenController? returning;
  void minimize(ListenController player) {
    if (transferred || busy || ModalRoute.of(context)?.isCurrent != true) {
      return;
    }
    final route = ModalRoute.of(context);
    if (route is ReaderRoute<Object?>) {
      route.listening = true;
      route.docking = true;
    }
    player.parkQuestion(askHost.currentState?.park());
    transferred = true;
    player.r.onFocusBoundary = null;
    player.r.openAnother = null;
    player.r.music?.minimized(on: true);
    widget.session.tv?.detach(player.r);
    widget.session.returningToShelf(widget.book.id, player.r.look.way);
    widget.minimize!(player);
    Navigator.pop(context);
  }

  late final talkDesk = voiceDesk(widget.session);
  VoiceDesk? _desk;
  ChatHub? _chat;
  ReturnDesk? _returned;
  QuietDesk? _quiet;
  bool _speakable = true, _starting = false, _resumes = false;
  late bool _recalls = widget.recalls;
  final _voiceReady = Completer<ListenController>();

  Future<void> _recall() async {
    final way = await showPreviously(
      context,
      widget.session,
      widget.book,
      opened: opened,
      voice: _voiceReady.future,
    );
    if (!mounted) return;
    if (way == null) return close();
    setState(() => _recalls = false);
    way == ReadingWay.focus
        ? tvControls?.swap(goesOn: true)
        : tvControls?.startListening();
  }

  ChatHub? chatIn(ReadingSession r) {
    final session = widget.session;
    if (!mounted ||
        session.offline ||
        session.api.isDisplay ||
        !session.reader.canAsk ||
        !newChatOn(context)) {
      return null;
    }
    return _chat ??= ChatHub(
      context,
      session,
      page: OpenBook(
        widget.book,
        r,
        places,
        talked: talked,
        contents: () => _contents(r),
      ),
    )..live.addListener(_voiced);
  }

  void _voiced() {
    final now = _chat?.live.mayTalk ?? false;
    if (!mounted || now == _speakable) return;
    setState(() => _speakable = now);
  }

  void findVoice(ReadingSession r) {
    if (chatIn(r) != null) return _voiced();
    unawaited(
      talkDesk.then((desk) {
        if (mounted && desk != null) setState(() => _desk = desk);
      }),
    );
  }

  void quieten(ReadingSession r) {
    r.stopVoice?.call();
    r.pause();
  }

  void _chatLeft() {
    if (!(_chat?.live.on.value ?? false)) _resumes = false;
  }

  bool get _canCarryOn {
    final r = reader;
    return mounted &&
        r != null &&
        _resumes &&
        r.listening &&
        !(r.narrating?.call() ?? false) &&
        !(_chat?.live.on.value ?? false) &&
        ModalRoute.of(context)?.isCurrent == true;
  }

  void carryOn() {
    if (!_canCarryOn) return;
    _resumes = false;
    reader!.setNarration?.call(true);
  }

  Future<void> askHere({
    String? question,
    PagePassage? passage,
    bool explain = false,
  }) async {
    final r = reader;
    final hub = r == null ? null : chatIn(r);
    if (r == null || hub == null) return;
    _resumes |= r.listening && (r.narrating?.call() ?? false);
    quieten(r);
    FocusManager.instance.primaryFocus?.unfocus();
    void ask() => unawaited(
      hub.ask(question: question, passage: passage, explain: explain),
    );
    if (displayOf(context).roomy &&
        WideRoom.talks(MediaQuery.sizeOf(context))) {
      ask();
      if (passage != null) _showAsked(r, passage);
      setState(() {
        _beside = hub;
        _asked = passage ?? _asked;
      });
      if (!heldScreen()) hub.desk.focus.requestFocus();
      return;
    }
    final chat = showPage<void>(
      context,
      ChatRoute.within(hub),
      location: ReaderLocation(['ask', widget.book.id], widget.book.title),
    );
    ask();
    await chat;
    if (mounted) hub.desk.focus.unfocus();
    _chatLeft();
  }

  late final sounds = SoundHost.of(context);
  ChatHub? _beside;
  PagePassage? _asked;
  final _pageKeys = FocusNode(debugLabel: 'Page');
  ({String href, int left, int asked})? _spot;

  void _showAsked(ReadingSession r, PagePassage passage) {
    if (passage.href != r.href) return;
    final asked = passage.range.start;
    _spot = (href: r.href, left: _spot?.left ?? r.offset, asked: asked);
    r.seek(asked);
  }

  void _returnFromAsked() {
    final spot = _spot, r = reader;
    _spot = null;
    if (spot == null || r == null) return;
    if (r.href == spot.href && r.offset == spot.asked) r.seek(spot.left);
  }

  void _alone() {
    _beside?.desk.turnAway();
    _returnFromAsked();
    setState(() => _beside = _asked = null);
    _pageKeys.requestFocus();
    _chatLeft();
  }

  VoidCallback? talkingIn(ReadingSession r) {
    if (newChatOn(context)) {
      return switch (chatIn(r)) {
        final hub? when hub.live.mayTalk => () => unawaited(_talk(r, hub)),
        _ => null,
      };
    }
    return switch (_desk) {
      final desk? => () => talkHere(
        context,
        widget.session,
        r,
        widget.book,
        desk,
        places: places,
        contents: () => _contents(r),
      ),
      _ => null,
    };
  }

  ReturnDesk? _returns(ReadingSession r) {
    if (!displayOf(context).mobile || !pageMeetsEdges(context)) return null;
    if (widget.resume != null) return null;
    final move = widget.move;
    return ReturnDesk.of(
      widget.session,
      widget.book,
      r,
      resumed:
          widget.href == null &&
          widget.citation == null &&
          widget.person == null &&
          !widget.startListening &&
          (move == null || move.way == ReadingWay.page),
    );
  }

  ReturnTalk? _returnTalk(ReadingSession r, ReturnDesk desk) {
    final hub = _canAsk ? chatIn(r) : null;
    if (hub == null || !hub.live.mayTalk) return null;
    return desk.talk((reason) => unawaited(_talk(r, hub, reason: reason)));
  }

  Future<void> _talk(
    ReadingSession r,
    ChatHub hub, {
    TalkReason? reason,
  }) async {
    if (_starting) return;
    _starting = true;
    final ready = hub.live.ready || await hub.live.settled();
    _starting = false;
    if (!mounted || ModalRoute.of(context)?.isCurrent == false) return;
    if (!ready) return toast(context, hub.live.whyNot(context.words));
    r.pause();
    hub.talk(reason: reason);
  }

  Future<void> talked(VoiceDeeds? deeds) async {
    if (deeds != null && mounted) await afterTalk(context, deeds);
    if (mounted && _canCarryOn) ChatHub.offerListening(context, carryOn);
  }

  ListenController? listener;
  TvPlaces? tvPlaces;
  TvControls? tvControls;
  bool busy = false, controls = false, showModes = false, carried = false;
  bool listeningIndex = false, arrived = false;
  late final _speech = Dictation().available();

  void dismissIndex() => setState(() => listeningIndex = false);
  void hide() {
    if (mounted && controls) {
      setState(() {
        controls = false;
        showModes = false;
      });
    }
  }

  void back() {
    if (_chat?.live case final live? when live.active && live.expanded) {
      live.minimise();
      return;
    }
    if (_beside != null) return _alone();
    final r = reader, ask = askHost.currentState;
    if (ask?.minimized != true && (ask?.dismiss() ?? false)) return;
    if (r?.openOver.closeTopmost() ?? false) return;
    if (ask?.dismiss() ?? false) return;
    if (listeningIndex && r?.listening == true) {
      dismissIndex();
      return;
    }
    if (_ends != null && r != null && r.turns.active) {
      r.turns.acts?.leave(TurnChoice.stay);
      return;
    }
    if (tvPlaces?.goBack() ?? false) return;
    if (r?.cancelSeek case final cancel?) {
      cancel();
      return;
    }
    final couch = displayOf(context).couch;
    if (controls &&
        (couch || r?.listening != true && !pageMeetsEdges(context))) {
      hide();
      return;
    }
    if (couch && r != null && listener?.canPause == true) return _leaveBook(r);
    final observer = ReaderNavigation.of(context);
    final finishing = close();
    observer?.deferClose(finishing);
  }

  void reveal() {
    if (mounted && !busy && !controls) setState(() => controls = true);
  }

  bool _inFront = true;

  void _comesBack() {
    final front = ModalRoute.isCurrentOf(context) ?? true;
    if (front == _inFront) return;
    _inFront = front;
    if (front) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _aloneAgain());
    }
  }

  void _aloneAgain() {
    if (!mounted || busy || ModalRoute.of(context)?.isCurrent != true) return;
    widget.session.backAtBook?.call();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _comesBack();
    final near = displayOf(context);
    mobilePace = near.mobile || near.couch;
    reader?.playback.mobilePace = mobilePace;
    if (!arrived) {
      controls = pageMeetsEdges(context);
      opened = open();
    }
    arrived = true;
    if (near.mobile) unawaited(widget.session.focusProfile.ready);
  }

  @override
  void initState() {
    super.initState();
    places = Places(Bookmarks(widget.session.api, widget.book.id));
    WidgetsBinding.instance.addObserver(this);
    if (!widget.session.offline && !widget.session.api.isDisplay) {
      unawaited(widget.session.alerts.opened(widget.book.title));
    }
    returning = widget.resume;
    if (_recalls) {
      WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_recall()));
    }
    DeviceReports.of(widget.session.api)?.focusing = _focusing;
    widget.session.heard.addListener(_giveWay);
  }

  void _giveWay() {
    if (widget.session.heard.value == null) return;
    reader?.setNarration?.call(false);
    reader?.pause();
    reader?.music?.rest();
  }

  bool _focusing() => reader?.focus ?? false;

  Future<ReadingSession> open() async {
    final took = Stopwatch()..start();
    final r =
        returning?.r ??
        await ReadingSession.open(
          widget.session.api,
          widget.session.reader.id,
          widget.book.id,
          widget.href,
          ready: openingSpot?.ready,
          annotations: widget.session.notes,
          book: widget.book,
          downloads: widget.session.downloads,
          offline: widget.session.offline,
          waiting: widget.session.waiting,
        ).onError<ApiFailure>((failure, trace) {
          widget.session.tellGone(widget.book.id, gone: true);
          Error.throwWithStackTrace(failure, trace);
        }, test: (failure) => failure.code == 'book_not_found');
    if (widget.startListening && !r.original) {
      r.focus = false;
      r.listening = true;
    }
    if (widget.move?.way case final way? when !r.original) {
      way == ReadingWay.listen ? r.listen() : r.mode(way == ReadingWay.focus);
    }
    if (mounted) await PagesReady.open(context, r);
    if (mounted) {
      if (widget.citation != null && !r.markCitation(widget.citation!)) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) {
            toast(context, context.words.tvReaderCitationChanged);
          }
        });
      }
      if (r.music case final music?) {
        music.minimized(on: false);
      } else if ((displayOf(context).mobile || displayOf(context).couch) &&
          !widget.session.offline &&
          r.editions.saved == null &&
          widget.book.loan == null) {
        final w = context.words;
        ReadingMusic(
          widget.session,
          r,
          widget.book.id,
          words: (
            next: w.musicNext,
            play: w.musicPlay,
            pause: w.musicPause,
            heading: w.musicTitle,
          ),
          screenReader: MediaQuery.accessibleNavigationOf(context),
          unlocked: AppLockScope.of(context)?.whenOpen,
        );
      }
      sounds?.music.value = r.music;
      r.playback.mobilePace = mobilePace;
      r.connectFonts(widget.session.fonts);
      r.onFocusBoundary = () => unawaited(nextFocus(r));
      if (mobilePace) {
        r.onFocusEnd = () => endFocus(r);
        r.playback.easesIn = true;
      }
      r.openAnother = (book) => close(next: book);
      bool active() =>
          mounted && !busy && ModalRoute.of(context)?.isCurrent == true;
      widget.session.tv?.attach(r, active);
      widget.session.openPage(
        this,
        () => (book: widget.book.id, href: r.href, offset: r.offset),
      );
      if (widget.session.api.isDisplay || displayOf(context).couch) {
        tvPlaces = TvPlaces(
          r,
          active,
          (there) => askWhichOfTwo(context, r, there),
          followed: (place, {required begun}) =>
              sayFollowed(context, r, place, begun: begun),
          went: () => toast(context, context.words.tvPlaceBackReturns),
          failed: (e) => toast(context, humanError(e)),
        );
        final tv = tvControls = TvControls(
          r,
          words: () => context.words,
          places: places,
          voice: listener,
        );
        tvPlaces!.goOn = tv.play;
        if (!r.original && r.look.ownWay != tv.way) r.look.chooseWay(tv.way);
        final cards = TvCards(context, tv);
        tv.shows = (card) => unawaited(cards.show(card));
        _ends = TvEnds(
          context,
          widget.session,
          widget.book,
          tv,
          load: load,
          close: () => unawaited(close()),
        );
        widget.session.showOnTv(tv);
        if (widget.speaks && r.listening) tv.startListening();
      }
      if (returning == null) {
        WidgetsBinding.instance.addPostFrameCallback(
          (_) => DeviceReports.of(widget.session.api)?.bookOpened(took.elapsed),
        );
      }
      final asks =
          r.edition.placeElsewhere != null &&
          widget.resume == null &&
          widget.href == null;
      setState(() {
        reader = r;
        _returned = _returns(r);
        _quiet = displayOf(context).couch
            ? null
            : QuietDesk.of(
                widget.session,
                widget.book,
                r,
                visit: _returned?.visit,
              );
        carried =
            r.edition.placeNotice != null &&
            !asks &&
            widget.resume == null &&
            widget.href == null;
      });
      ReaderRoute.wordsCame(this);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && reader == r) findVoice(r);
      });
      if (widget.from case final from? when r.listening && tvControls == null) {
        unawaited(SessionHands(r, places, from).readOn(from));
      }
      if (displayOf(context).mobile &&
          returning == null &&
          widget.href == null &&
          !asks &&
          !carried) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && reader == r) offerLibraryPlace(context, r, load);
        });
      }
      if (asks || returning == null && widget.href == null) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && reader == r) {
            unawaited(
              asks
                  ? settleOtherCopy(context, r, load)
                  : settleUnsentPlace(context, r, load),
            );
          }
        });
      }
      if (carried && !displayOf(context).mobile) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) toast(context, context.words.readerPlaceOtherEdition);
        });
      }
      if (widget.person case final String person
          when widget.session.reader.canAsk) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (active() && reader == r) {
            unawaited(
              openXray(
                askHost.currentContext ?? context,
                widget.session,
                widget.book,
                r,
                name: person,
              ),
            );
          }
        });
      }
    } else {
      r.dispose();
    }
    return r;
  }

  late bool opensContents = widget.move == HeldMove.contents;

  void startContents(VoidCallback show) {
    opensContents = false;
    final arriving = ModalRoute.of(context)?.animation;
    void when(AnimationStatus status) {
      if (status != AnimationStatus.completed) return;
      arriving?.removeStatusListener(when);
      if (mounted && ModalRoute.of(context)?.isCurrent == true) show();
    }

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (arriving == null || arriving.isCompleted) {
        when(AnimationStatus.completed);
      } else {
        arriving.addStatusListener(when);
      }
    });
  }

  TvEnds? _ends;

  void turnChapter(ReadingSession r, bool Function() current) {
    final at = r.section, past = r.pastHere;
    final next = turnToNext(
      context.words,
      widget.session,
      r,
      pace: r.wpm,
      waits: turnWaits(context, r, ReadingWay.focus),
    );
    r.turns.show(
      next,
      TurnActs(
        advance: () async {
          if (r.section != at || busy) return false;
          unawaited(r.complete('focus', automatic: true));
          await load(next.section, 0);
          if (!mounted || r.section != next.section) return false;
          passTitle(r, next);
          return true;
        },
        begin: () {
          final here = current();
          r.turns.clear();
          if (here && !r.playing) r.start();
        },
        leave: (choice) => leaveTurn(r, past, choice),
      ),
    );
  }

  void endFocus(ReadingSession r) {
    if (!mounted || reader != r || !r.focus || busy) return;
    if (_ends?.reached() ?? false) return;
    final past = r.pastHere;
    r.turns.show(
      turnToEnd(context.words, widget.session, r, book: widget.book.title),
      TurnActs(
        advance: () async => false,
        begin: () {},
        leave: (choice) => leaveTurn(r, past, choice),
      ),
    );
  }

  void leaveTurn(ReadingSession r, PastChapter? past, TurnChoice choice) {
    final ending = r.turns.turn?.ending ?? false;
    r.turns.clear();
    if (choice != TurnChoice.close) r.seek(r.playback.position);
    switch (choice) {
      case TurnChoice.close:
        unawaited(close());
      case TurnChoice.review when past != null:
        unawaited(lookBack(context, widget.session, widget.book, r, past));
      case TurnChoice.proceed when ending:
        unawaited(finishBook(context, widget.session, widget.book));
      case _:
    }
  }

  int _activity = 0;
  Future<void> nextFocus(ReadingSession r) async {
    final turn = _activity, at = r.section;
    bool current() =>
        mounted &&
        turn == _activity &&
        r.focus &&
        reader == r &&
        ModalRoute.of(context)?.isCurrent == true;
    if (!current() || busy) return;
    if (_ends?.reached() ?? false) return;
    final goesOn = r.chapterGoesOn;
    final number = goesOn || r.chapter(r.href) == null ? null : r.closing;
    final past = r.pastFile;
    if (goesOn) unawaited(r.complete('focus', automatic: true));
    if (number != null && mobilePace) {
      turnChapter(r, current);
      return;
    }
    if (number != null) {
      final result = await showGeneralDialog<NextChoice>(
        context: context,
        barrierColor: base.withValues(alpha: .94),
        transitionDuration: motion(context, 150),
        pageBuilder: (c, _, _) =>
            FocusNext(number, review: past != null && _canAsk),
      );
      if (!mounted ||
          !current() ||
          r.section != at ||
          r.offset != r.text.length ||
          busy) {
        return;
      }
      if (result != NextChoice.proceed) {
        r.seek(r.playback.position);
      }
      if (result == NextChoice.review && past != null) {
        await lookBack(context, widget.session, widget.book, r, past);
        return;
      }
      if (result != NextChoice.proceed) return;
      unawaited(r.complete('focus', automatic: true));
    }
    final next = r.following ?? at + 1;
    await load(next, 0);
    if (current() && r.section == next && r.offset == 0 && !r.playing) {
      r.toggle();
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _returned?.resumed();
      unawaited(places.refresh());
      unawaited(reader?.refreshMarks());
    }
    if (state != AppLifecycleState.resumed) {
      _activity++;
      if (transferred) return;
      reader?.pause();
      if (!busy) unawaited(reader?.save().catchError((Object _) => false));
    }
  }

  @override
  void dispose() {
    widget.session.heard.removeListener(_giveWay);
    _pageKeys.dispose();
    if (reader?.music case final music? when sounds?.music.value == music) {
      sounds?.music.value = null;
    }
    WidgetsBinding.instance.removeObserver(this);
    widget.session.alerts.reading = false;
    final reports = DeviceReports.of(widget.session.api);
    if (reports?.focusing == _focusing) reports?.focusing = null;
    tvPlaces?.dispose();
    if (tvControls case final tv?) {
      widget.session.leaveTv(tv);
      tv.dispose();
    }
    _chat?.dispose();
    _quiet?.dispose();
    _returned?.dispose();
    widget.session.tv?.detach(reader);
    widget.session.closePage(this);
    places.dispose();
    if (!transferred) reader?.dispose();
    super.dispose();
  }

  void restorePull() {
    final route = ModalRoute.of(context);
    if (route is ReaderRoute<Object?>) route.restorePull();
  }

  Future<void> close({CatalogBook? next, VoidCallback? destination}) async {
    if (busy || transferred) return;
    final r = reader;
    if (r == null) {
      Navigator.pop(context);
      return;
    }
    r.stopVoice?.call();
    r.pause();
    setState(() => busy = true);
    try {
      var keepLocal = await r.save();
      if (!keepLocal) {
        if (!mounted) return;
        restorePull();
        final decision = await askWhichPlace(context, r);
        if (!mounted || decision == null) return;
        if (decision == WhichPlace.there && r.journal.begun) {
          await r.saving.leave(r.journal.remote);
        }
        if (decision == WhichPlace.here) {
          keepLocal = true;
          r.journal.acceptRevision();
          if (!await r.save()) {
            if (mounted) {
              toast(context, context.words.clientYourPlaceChangedAgain);
            }
            return;
          }
        }
      }
      if (mounted) {
        widget.onReturn?.call(
          keepLocal ? ReadingSpot.saved(widget.book, r) : null,
        );
        widget.session.returningToShelf(widget.book.id, r.look.way);
        destination?.call();
        leavePage(context, next);
      }
    } on Object catch (e) {
      if (!mounted) return;
      restorePull();
      final leave = await showSpokenDialog<bool>(
        context: context,
        builder: (c) => AlertDialog(
          title: Text(c.words.clientCouldnTSaveThisPlace),
          content: Text(humanError(e)),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(c.words.studyKeepReading),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, true),
              child: Text(c.words.clientLeaveWithoutSaving),
            ),
          ],
        ),
      );
      if (mounted && leave == true) {
        widget.onReturn?.call(null);
        widget.session.returningToShelf(widget.book.id, r.look.way);
        destination?.call();
        leavePage(context);
      }
    } finally {
      if (mounted) setState(() => busy = false);
      _aloneAgain();
    }
  }

  Future<void> load(int section, int offset) async {
    if (busy) return;
    setState(() => busy = true);
    try {
      await reader!.load(section, offset);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => busy = false);
      _aloneAgain();
    }
  }

  PassageActions passageActions(
    ReadingSession r,
    ReadingPassage passage, {
    required bool voice,
  }) {
    final range = passage.range;
    final text = r.text;
    bool stillHere() {
      if (!mounted || reader != r) return false;
      if (r.text == text &&
          r.href == passage.href &&
          anchorQuote(r.text, range.start, range.end) == passage.quote) {
        r.stopVoice?.call();
        FocusManager.instance.primaryFocus?.unfocus();
        return true;
      }
      toast(context, context.words.clientThatPassageIsNoLongerInThis);
      return false;
    }

    VoidCallback? startTalk(VoiceDesk? desk) {
      if (desk == null) return null;
      return () {
        if (!stillHere()) return;
        unawaited(
          talkHere(
            context,
            widget.session,
            r,
            widget.book,
            desk,
            places: places,
            contents: () => _contents(r),
            selection: range,
          ),
        );
      };
    }

    return (
      talk: voice ? talkDesk.then(startTalk) : null,
      annotate: () async {
        if (stillHere()) {
          await note(range, exact: true);
        }
      },
    );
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
        chapter: r.asked((r.section, range.start)),
        body: '',
      );
      if (mounted) {
        toastUnseen(context, context.words.readerOriginalHighlighted);
        await r.refreshMarks();
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      marking = false;
    }
  }

  Future<void> note(
    ReadRange range, {
    bool speak = false,
    bool exact = false,
  }) async {
    final r = reader!..pause();
    if (widget.session.api.isDisplay) {
      await handOff(
        context,
        widget.session.notebook,
        widget.book.id,
        r.href,
        r.asked((r.section, range.start)),
        range.start,
        r.text.substring(range.start, range.end),
        speak: speak,
        handed: (draft) => widget.session.tv?.guest.handOver(
          HandKind.draft,
          book: widget.book.id,
          target: draft,
          title: widget.book.title,
        ),
      );
      return;
    }
    final existing = exact
        ? r.markup?.exact(range.start, range.end)
        : r.markup?.overlap(range.start, range.end);
    final saved = await showWriting(
      context,
      AnnotationEditor(
        widget.session.notes,
        forms: r.noteForms,
        topics: r.noteTopics,
        original: existing,
        passage: existing != null
            ? null
            : (
                book: widget.book.id,
                href: r.href,
                text: r.text,
                start: range.start,
                end: range.end,
                chapter: r.asked((r.section, range.start)),
              ),
      ),
    );
    if (mounted && saved == true) await r.refreshMarks();
  }

  @override
  Widget build(BuildContext context) => SoundControl(
    child: KeepsPlace(
      child: ToneScope(
        Tones.dark,
        child: Theme(
          data: readerTheme(Tones.dark, phone: displayOf(context).mobile),
          child: _body(context),
        ),
      ),
    ),
  );
  Widget _body(BuildContext context) => StaysAwake(
    watch: Listenable.merge([reader, reader?.turns, reader?.speaking]),
    need: () => switch (reader) {
      null => null,
      final r when r.focus && r.playing || r.turns.moving =>
        ScreenNeed.throughout,
      final r
          when r.listening && r.speaking.value && displayOf(context).couch =>
        ScreenNeed.throughout,
      _ => ScreenNeed.whileTouched,
    },
    turn: () => switch (reader) {
      final r? when !r.listening => (r.section, r.offset),
      _ => null,
    },
    child: Offstage(
      offstage: _recalls,
      child: _content(context, displayOf(context).mobile ? openingSpot : null),
    ),
  );

  Widget _content(BuildContext context, ReadingSpot? saved) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (popped, _) {
      if (!popped) back();
    },
    child: Scaffold(
      resizeToAvoidBottomInset: false,
      backgroundColor: Colors.black,
      body: BookChat(
        askHere,
        child: BesideTalk(
          hub: _beside,
          passage: _asked,
          leave: _alone,
          turned: _pageKeys.requestFocus,
          find: switch (reader) {
            final r? => () => unawaited(_find(r)),
            _ => null,
          },
          look: BesideLook.of(context, reader),
          child: ReaderAskHost(
            widget.session,
            widget.book,
            key: askHost,
            onRestore: () {
              reader?.pause();
              reader?.stopVoice?.call();
            },
            takeQuestion: widget.resume?.takeQuestion,
            passageActions: widget.resume == null
                ? null
                : (passage) => passageActions(
                    widget.resume!.r,
                    passage,
                    voice: displayOf(context).mobile,
                  ),
            child: Stack(
              fit: StackFit.expand,
              children: [
                Pending(
                  opened,
                  (r) => ListenableBuilder(
                    listenable: r,
                    builder: (c, _) => _cornered(c, r, _view(c, r)),
                  ),
                  initial: widget.resume?.r,
                  waiting: saved != null
                      ? ReadingStill(widget.session, saved, close: close)
                      : !widget.startListening &&
                            (displayOf(context).mobile ||
                                displayOf(context).couch)
                      ? OpeningPage(widget.book.title)
                      : null,
                  retry: retryOpen,
                  failure: saved == null
                      ? null
                      : (error) => Stack(
                          fit: StackFit.expand,
                          children: [
                            Notice(humanError(error), retry: retryOpen),
                            cancelOpening(context),
                          ],
                        ),
                ),
                if (reader case final r?
                    when carried && displayOf(context).mobile)
                  CarriedPlace(
                    r,
                    hidden: controls && !pageMeetsEdges(context),
                    raised:
                        pageMeetsEdges(context) &&
                        (controls ||
                            MediaQuery.accessibleNavigationOf(context)),
                    go: load,
                    contents: () => _contents(r),
                    close: () => setState(() => carried = false),
                  ),
                if (reader == null &&
                    saved == null &&
                    !displayOf(context).couch)
                  cancelOpening(context),
              ],
            ),
          ),
        ),
      ),
    ),
  );

  bool get _canAsk => widget.session.reader.canAsk && !widget.session.offline;

  Future<void> _ask(ReadingSession r) {
    if (newChatOn(context)) return askHere();
    r.stopVoice?.call();
    r.pause();
    final asking = askFromReading(
      askHost.currentContext ?? context,
      widget.session,
      widget.book,
      null,
      chapterNumber(r),
    );
    final music = displayOf(context).couch ? r.music : null;
    return music?.during(asking) ?? asking;
  }

  void _contents(ReadingSession r, {bool saved = false}) => chapters(
    context,
    r,
    places,
    load,
    offline: widget.session.offline,
    bookmarks: saved,
    acts: (
      about: widget.about == null
          ? null
          : () => close(destination: widget.about),
      write: widget.session.api.isDisplay ? null : _write,
      review: !_canAsk
          ? null
          : (
              found: (chapter) =>
                  hasReview(widget.session, widget.book, chapter),
              open: (context, chapter) => showReview(
                context,
                widget.session,
                widget.book,
                chapter,
                quiet: _quiet,
              ),
            ),
    ),
  );

  Future<bool> _write(BuildContext context, Annotation original) async =>
      await showWriting(
        context,
        AnnotationEditor(
          widget.session.notes,
          forms: reader!.noteForms,
          topics: reader!.noteTopics,
          original: original,
        ),
      ) ==
      true;

  Future<void> _find(ReadingSession r) async {
    final cornered = controls && pageMeetsEdges(context);
    hide();
    await findInBook(askHost.currentContext ?? context, r, widget.book.id);
    if (cornered) reveal();
  }

  void _look(BuildContext context, ReadingSession r, Growth? from) =>
      widget.look?.call(
        OverReader.of(
          context,
          r,
          from: from,
          load: load,
          leave: (next) =>
              unawaited(close(destination: () => widget.then?.call(next))),
        ),
      );

  void _leaveBook(ReadingSession r) {
    final player = listener;
    if (r.listening && player != null && widget.minimize != null) {
      return minimize(player);
    }
    unawaited(close());
  }

  Widget _cornered(BuildContext c, ReadingSession r, Widget view) {
    if (!r.listening) listener = null;
    if (r.original || !pageMeetsEdges(c)) return view;
    final notebook = widget.notebook;
    return Stack(
      fit: StackFit.expand,
      children: [
        ListenableBuilder(
          listenable: Listenable.merge([_returned]),
          builder: (context, child) => ExcludeSemantics(
            excluding: _returned?.visit.leaf ?? false,
            child: child,
          ),
          child: view,
        ),
        CornerKeys(
          r,
          leave: back,
          step: listener?.skip,
          child: CornersHost(
            widget.session,
            widget.book,
            r,
            key: ValueKey(('corners', r)),
            places: places,
            player: listener,
            returning: _returned,
            shown: controls,
            acts: CornerActs(
              stage: _pageKeys,
              close: () => _leaveBook(r),
              reveal: reveal,
              hide: hide,
              contents: () => _contents(r),
              look: widget.look == null ? null : (from) => _look(c, r, from),
              places: () => _contents(r, saved: true),
              find: () => unawaited(_find(r)),
              ask: _canAsk ? () => _ask(r) : null,
              talk: _canAsk ? talkingIn(r) : null,
              notebook: notebook == null
                  ? null
                  : () => close(destination: notebook),
            ),
          ),
        ),
        if (_returned case final desk?)
          ReturnOver(desk, go: load, talk: () => _returnTalk(r, desk)),
      ],
    );
  }

  Future<void> _tvContents(ReadingSession r) async {
    final session = widget.session, book = widget.book;
    final place = await showTvContents(
      context,
      r,
      places,
      reviewed: _canAsk ? (past) => hasReview(session, book, past) : null,
    );
    if (place == null || !mounted) return;
    if (place.review case final past?) {
      quieten(r);
      return lookBack(context, session, book, r, past);
    }
    final reads = tvControls?.playing ?? false;
    quieten(r);
    await load(place.section, place.offset);
    if (place.way == ReadingWay.listen) return tvControls?.startListening();
    if (place.way case final way?) return tvControls?.setMode(way);
    if (reads && mounted && r.section == place.section) tvControls?.play();
  }

  Future<bool> _tvMore(ReadingSession r) async {
    final speaks = widget.session.api.isDisplay && await _speech;
    final range = r.visiblePage;
    final music = r.music;
    if (!mounted) return true;
    VoidCallback quietly(VoidCallback open) => () {
      quieten(r);
      open();
    };
    return showTvMore(
      context,
      widget.session,
      widget.book.title,
      PluginViews(
        widget.session.api,
        PluginSlot.reader,
        book: widget.book.id,
        href: r.href,
      ),
      (
        find: quietly(() => unawaited(_find(r))),
        talk: speaks && _canAsk ? talkingIn(r) : null,
        voice: r.listening ? listener : null,
        notebook: widget.notebook == null
            ? null
            : () => close(destination: widget.notebook),
        speak: !speaks || range == null
            ? null
            : quietly(() => unawaited(note(range, speak: true))),
        note: range == null ? null : quietly(() => unawaited(note(range))),
        about: widget.about == null
            ? null
            : () => close(destination: widget.about),
        printed: r.edition.layout == 'pdf'
            ? quietly(() => unawaited(_printed(r)))
            : null,
        music: music == null || !music.offered
            ? null
            : () => unawaited(openCouchMusic(context, music)),
      ),
    );
  }

  Future<void> _printed(ReadingSession r) async {
    try {
      await r.showPrinted(true);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  Future<void> _mark(TvControls tv) async {
    try {
      await tv.bookmark(on: !tv.bookmarked);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  Widget _view(BuildContext c, ReadingSession r) {
    final d = displayOf(c);
    final canAsk = _canAsk;
    final talk = canAsk ? talkingIn(r) : null;
    void ask() => unawaited(_ask(r));
    void showContents() => _contents(r);
    if (opensContents) startContents(showContents);
    ReadingDock dock({
      ValueChanged<BuildContext>? display,
      bool speaks = false,
    }) {
      final tools = ReadingTools(widget.session, widget.book, r);
      void paused(VoidCallback open) {
        r.stopVoice?.call();
        r.pause();
        open();
      }

      return ReadingDock(
        r,
        display: display,
        talk: speaks ? talk : null,
        contents: () {
          if (r.listening && listeningIndex) {
            dismissIndex();
          } else if (r.listening && d.splitPlayer) {
            unawaited(places.refresh());
            setState(() => listeningIndex = true);
          } else {
            paused(showContents);
          }
        },
        ask: canAsk ? ask : null,
        xray: canAsk ? () => paused(() => tools.xray(c)) : null,
        chooseMode: () => paused(() => tools.mode(c)),
      );
    }

    Widget focusDock({ValueChanged<BuildContext>? display}) =>
        dock(display: display, speaks: display != null);

    Widget mode(Widget child) => PageAir(
      r,
      widget.session.focusProfile,
      dims: d.mobile,
      child: ReadingModeTransition(
        key: ObjectKey(r),
        mode: r.listening
            ? ReadingWay.listen
            : r.focus
            ? ReadingWay.focus
            : ReadingWay.page,
        enabled: d.mobile,
        child: child,
      ),
    );
    Widget pullToClose(Widget child) => PlayerPull(
      enabled: d.mobile,
      minimize: close,
      allowed: () =>
          !busy &&
          !transferred &&
          r.cancelSeek == null &&
          askHost.currentState?.hasQuestion != true,
      child: child,
    );
    ListenView listens() => ListenView(
      r,
      widget.session,
      widget.book,
      close,
      dock(speaks: d.mobile),
      back: back,
      index: listeningIndex
          ? ReadingIndex(
              r,
              places,
              offline: widget.session.offline,
              saved: false,
              onSelect: (target) {
                dismissIndex();
                if (target == null) return;
                r.stopVoice?.call();
                unawaited(load(target.$1, target.$2));
              },
            )
          : null,
      bookmark: widget.session.offline ? null : BookmarkButton(places, r),
      resume: returning,
      minimize: widget.minimize == null ? null : minimize,
      transferred: () => transferred,
      ready: (now) {
        setState(() {
          listener = now;
          tvControls?.voice = now;
        });
        if (now != null && !_voiceReady.isCompleted) _voiceReady.complete(now);
      },
      tapped: () => controls ? hide() : reveal(),
    );
    if (r.listening && !d.couch) return mode(listens());
    if (!r.listening) returning = null;
    if (r.original && d.couch) {
      return TvPrint(r, widget.session, widget.book, places, close, back: back);
    }
    if (r.original) {
      final underGlass = d.mobile && d.w >= 350;
      return pullToClose(
        ToneGround(
          d.mobile ? phoneCanvas : Colors.black,
          child: SafeArea(
            top: !underGlass,
            bottom: !underGlass,
            child: PrintedReader(
              r,
              widget.session,
              widget.book,
              places,
              close,
              back: back,
            ),
          ),
        ),
      );
    }
    final edges = pageMeetsEdges(c);
    PageBody body() => PageBody(
      r,
      (range) => note(range, exact: true),
      linkedPassage: widget.href,
      reveal: edges && controls ? hide : reveal,
      turned: edges ? hide : null,
      barsShown: edges && controls,
      end: ChapterEnd(widget.session, widget.book, r, key: ValueKey(r.href)),
      endOf: (section) => d.couch || section + 1 < r.edition.chapters.length
          ? null
          : ChapterEnd(widget.session, widget.book, r, closing: true),
      under: switch (_quiet) {
        final desk? => (section, {required here}) => QuietUnder(
          desk,
          section,
          here: here,
          go: (href, offset) => readAt(c, r, (href, offset)),
        ),
        null => null,
      },
      highlight: widget.session.api.isDisplay ? null : highlight,
      ask: canAsk && !d.couch && !widget.session.api.isDisplay
          ? (quote, explain, range) {
              if (newChatOn(c)) {
                unawaited(
                  askHere(
                    passage: (href: r.href, range: range, quote: quote),
                    explain: explain,
                  ),
                );
                return;
              }
              r.pause();
              final actions = passageActions(r, (
                href: r.href,
                quote: quote,
                range: range,
              ), voice: d.mobile);
              askHost.currentState?.open(
                ReadingQuestion(
                  chapter: chapterNumber(r),
                  quote: quote,
                  explain: explain,
                ),
                anchor: (href: r.href, range: range),
                talk: actions.talk,
                annotate: actions.annotate,
              );
            }
          : null,
      lookup: widget.session.api.isDisplay
          ? null
          : (word) => showWord(c, r, widget.session, widget.book, word, note),
    );
    if (tvControls case final tv? when d.couch) {
      final tools = ReadingTools(widget.session, widget.book, r);
      Future<void> over(Future<Object?> Function() open) async {
        hide();
        final at = (r.section, r.offset, ReadingWay.page);
        final went = await open() == true;
        if (went || !mounted || reader != r) return;
        if (at == (r.section, r.offset, tv.way)) reveal();
      }

      VoidCallback paused(Future<Object?> Function() open) => () {
        quieten(r);
        unawaited(over(open));
      };

      VoidCallback beside(Future<Object?> Function() open) => () {
        if (!r.listening) quieten(r);
        unawaited(over(open));
      };

      return TvBook(
        widget.session,
        widget.book,
        r,
        tv,
        shown: controls,
        reveal: reveal,
        hide: hide,
        busy: busy,
        page: body,
        listen: listens,
        acts: TvActs(
          contents: beside(() => _tvContents(r)),
          bookmark: () => unawaited(_mark(tv)),
          ask: canAsk ? paused(() => _ask(r)) : null,
          xray: canAsk ? paused(() => tools.xray(c)) : null,
          music: switch (r.music) {
            final music? when music.offered => () => unawaited(
              openCouchMusic(c, music),
            ),
            _ => null,
          },
          about: widget.about == null
              ? null
              : () => close(destination: widget.about),
          read: (next) => unawaited(close(next: next)),
          themes: beside(
            () => showTvThemes(c, widget.session, tv, widget.book.title),
          ),
          more: beside(() => _tvMore(r)),
          back: back,
        ),
      );
    }
    final pageMode = !r.focus;
    void find() => unawaited(_find(r));
    Widget page() => Stack(
      fit: StackFit.expand,
      children: [
        PageControls(
          widget.session,
          widget.book,
          r,
          places,
          expanded: controls,
          reveal: reveal,
          switchModes: () {
            showModes = true;
            reveal();
          },
          showModes: showModes,
          hide: hide,
          back: close,
          find: find,
          contents: showContents,
          about: widget.about == null
              ? null
              : () => close(destination: widget.about),
          notebook: widget.notebook == null
              ? null
              : () => close(destination: widget.notebook),
          ask: canAsk ? ask : null,
          talk: talk,
          child: body(),
        ),
        if (busy)
          const SafeArea(
            child: Align(
              alignment: Alignment.topCenter,
              child: LinearProgressIndicator(),
            ),
          ),
      ],
    );
    return mode(
      pullToClose(
        ReadingFrame(
          r,
          widget.session,
          widget.book,
          close: close,
          find: find,
          controls: controls && !edges,
          dock: focusDock,
          extras: (trigger) => [
            if (talk != null) (c.words.readerTalk, talk),
            if (canAsk)
              (
                c.words.settingsXray,
                () => ReadingTools(widget.session, widget.book, r).xray(c),
              ),
            if (r.music case final music?
                when music.offered && (music.on || d.couch))
              (
                c.words.musicTitle,
                () => unawaited(
                  d.couch
                      ? openCouchMusic(c, music)
                      : showMusicCard(
                          trigger,
                          music,
                          origin: AlignmentDirectional.topEnd,
                        ),
                ),
              ),
          ],
          busy: busy,
          page: pageMode ? page() : null,
          escape: back,
          keys: _pageKeys,
        ),
      ),
    );
  }

  void retryOpen() {
    setState(() {
      opened = open()..ignore();
      _recalls = widget.recalls;
    });
    if (_recalls) unawaited(_recall());
  }

  Widget cancelOpening(BuildContext context) {
    final button = circle(context.words.clientCloseBook, Icons.close, close);
    if (displayOf(context).short) {
      return Positioned.fromRect(
        rect: CornerRoom.of(context).close,
        child: button,
      );
    }
    return Positioned(top: 6, left: 12, child: SafeArea(child: button));
  }
}
