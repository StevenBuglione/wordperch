import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../admin/correct_chapters.dart';
import '../artwork.dart' show BookLight;
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_menu.dart';
import '../listening_arrival.dart';
import '../listening_controls.dart';
import '../listening_layout.dart';
import '../page_room.dart';
import '../player_pull.dart';
import '../player_seat.dart';
import '../themes/listen.dart';
import '../tv/heard.dart';
import '../tv_places.dart';
import 'heard_book.dart';
import 'heard_chapters.dart';
import 'heard_corners.dart';
import 'heard_cover.dart';
import 'heard_elsewhere.dart';
import 'heard_jacket.dart';
import 'heard_refused.dart';
import 'heard_words.dart';
import 'recorded_book.dart';
import 'recorded_line.dart';

class HeardPage extends StatefulWidget {
  const HeardPage(
    this.session,
    this.book, {
    required this.close,
    this.minimize,
    this.instead,
    this.about,
    this.contents = false,
    super.key,
  });
  final LibrarySession session;
  final HeardBook book;
  final VoidCallback close;
  final VoidCallback? minimize;
  final ValueChanged<CatalogBook>? instead, about;
  final bool contents;

  static const ceiling = .25;

  @override
  State<HeardPage> createState() => _HeardPageState();
}

class _HeardPageState extends State<HeardPage> with WidgetsBindingObserver {
  late final _jacket = heardJacket(widget.session, widget.book);
  HeardBook get book => widget.book;

  VoidCallback get _leave => switch (widget.minimize) {
    final rest? when book.refusal == null => rest,
    _ => widget.close,
  };

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance
      ..addObserver(this)
      ..addPostFrameCallback((_) {
        if (!mounted) return;
        if (widget.contents) _chapters?.call();
        _tellSilent();
        _meet();
      });
    book.addListener(_meet);
    if (book is RecordedBook && book.refusal == null) {
      unawaited(
        correctsChapters(widget.session).then((may) {
          if (mounted && may) setState(() => _corrects = true);
        }),
      );
    }
  }

  static final _told = <String>{};

  void _tellSilent() {
    if (book.refusal != null) return;
    final silent = unheardChaptersIn(context, book.unheard);
    if (silent == null || !_told.add(book.id)) return;
    setState(() => _note = silent);
    _noted = Timer(const Duration(seconds: 8), () {
      setState(() => _note = null);
    });
  }

  String? _note;
  Timer? _noted;

  bool _corrects = false;

  void _tools(BuildContext anchor) => unawaited(
    listenTools(
      anchor,
      book,
      book.title,
      close: widget.close,
      reading: [
        if (_corrects)
          (
            context.words.libraryChaptersCorrect,
            Icons.format_list_numbered,
            () => unawaited(
              openChapterCorrections(context, widget.session, book.id),
            ),
          ),
      ],
    ),
  );

  bool _asking = false;
  HeardElsewhere? _unanswered;
  Timer? _wayBack;

  void _meet() {
    final there = book.elsewhere;
    if (_asking || there == null) return;
    if (there == _unanswered) {
      if (!book.playing) return;
      if (!there.begun) return book.stayHere();
    }
    if (ModalRoute.isCurrentOf(context) == false) return;
    _asking = true;
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      final answer = mounted ? await askElsewhere(context, book) : null;
      _asking = false;
      if (!mounted) return;
      _unanswered = answer == HeardAnswer.unanswered ? there : null;
      if (_unanswered != null) _meet();
      if (answer == HeardAnswer.went && displayOf(context).couch) {
        _wayBack?.cancel();
        _wayBack = Timer(TvPlaces.wayBack, () {});
        toast(context, context.words.tvPlaceBackReturns);
      }
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  bool _goBack() {
    if (!(_wayBack?.isActive ?? false)) return false;
    _wayBack?.cancel();
    unawaited(book.goBack());
    return true;
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.paused &&
        state != AppLifecycleState.detached) {
      return;
    }
    if (!book.keepsPlaying) book.pause();
    unawaited(book.save().catchError((Object _) => false));
  }

  @override
  void dispose() {
    _noted?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    book.removeListener(_meet);
    _wayBack?.cancel();
    super.dispose();
  }

  VoidCallback? get _chapters =>
      book.chapters.length < 2 || book.refusal != null
      ? null
      : () => unawaited(showHeardChapters(context, book));

  @override
  Widget build(BuildContext context) =>
      Material(type: MaterialType.transparency, child: _page(context));

  Widget _page(BuildContext context) {
    if (displayOf(context).couch) {
      return TvHeard(
        widget.session,
        book,
        _jacket,
        close: widget.close,
        leave: _leave,
        goBack: _goBack,
        instead: widget.instead,
        about: widget.about,
      );
    }
    final page = ListenableBuilder(
      listenable: book,
      builder: (context, _) => CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.mediaPlayPause): book.toggle,
          const SingleActivator(LogicalKeyboardKey.space): book.toggle,
          for (final (key, sign) in const [
            (LogicalKeyboardKey.mediaTrackPrevious, -1),
            (LogicalKeyboardKey.arrowLeft, -1),
            (LogicalKeyboardKey.mediaTrackNext, 1),
            (LogicalKeyboardKey.arrowRight, 1),
          ])
            SingleActivator(key): () => book.skip(sign),
          const SingleActivator(LogicalKeyboardKey.escape): _leave,
        },
        child: Focus(autofocus: true, child: _lit(context)),
      ),
    );
    return PopScope(
      canPop: widget.minimize == null,
      onPopInvokedWithResult: (gone, _) {
        if (!gone) _leave();
      },
      child: widget.minimize == null
          ? page
          : PlayerPull(minimize: _leave, child: page),
    );
  }

  Widget _lit(BuildContext context) {
    final stage = SafeArea(child: LayoutBuilder(builder: _stage));
    final contrast =
        Tones.of(context) == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    if (!pageMeetsEdges(context)) {
      return BookLight(
        widget.session,
        _jacket,
        dim: .09,
        immersive: true,
        picked: true,
        playing: book.playing,
        ceiling: HeardPage.ceiling,
        Stack(
          fit: StackFit.expand,
          children: [HeardCloth(widget.session, _jacket), stage],
        ),
      );
    }
    return ToneScope(
      contrast ? Tones.contrast : Tones.phoneDark,
      child: ListenTheme(
        widget.session,
        _jacket,
        () => StyleScope.of(context)!.settings,
        ceiling: HeardPage.ceiling,
        child: Stack(
          fit: StackFit.expand,
          children: [
            HeardCloth(widget.session, _jacket),
            const HeardShade(),
            stage,
            HeardCorners(
              book,
              close: widget.close,
              leave: _leave,
              chapters: _chapters,
              tools: _tools,
            ),
          ],
        ),
      ),
    );
  }

  Widget _stage(BuildContext context, BoxConstraints box) {
    final d = displayOf(context);
    final cornered = pageMeetsEdges(context);
    final layout = ListeningMetrics(
      viewport: box.biggest,
      screenHeight: MediaQuery.sizeOf(context).height,
      mobile: d.mobile,
      typeScale: MediaQuery.textScalerOf(context).scale(1),
      wrapped: ListeningMetrics.credited,
      corners: ListeningMetrics.cornersIn(context),
    );
    final route = switch (ModalRoute.of(context)) {
      final ReaderRoute<Object?> route when !route.reduced => route,
      _ => null,
    };
    final flight = d.readerChrome ? route?.motion : null;
    final cover = AnimatedScale(
      scale: book.playing ? 1 : .91,
      duration: motion(context, 420),
      curve: Curves.easeOutCubic,
      child: Hero(
        tag: ('listening', _jacket.id),
        curve: flight == null ? Curves.fastOutSlowIn : route!.jacketCurve,
        reverseCurve: flight,
        flightShuttleBuilder: flight?.jacket,
        createRectTween: route?.jacket ?? (a, b) => RectTween(begin: a, end: b),
        child: HeardCover(
          widget.session,
          _jacket,
          layout.landscape
              ? Size(math.min(box.maxWidth * .36, 260), layout.height)
              : PlayerSeat.room(layout),
        ),
      ),
    );
    final refused = book.refused(context.words);
    Widget controls(double lift) => refused != null
        ? HeardRefused(book, refused)
        : layout.lettered(
            ListeningControls(
              book,
              lift: lift,
              title: book.title,
              credit: book.credit(context.words),
              note: _note,
              bookLeft: cornered ? null : book.bookLeft(context.words),
              more: cornered ? null : _tools,
              contents: _chapters,
              short: layout.short && !layout.landscape,
              gapY: layout.gapY,
            ),
          );
    final said = switch (book.error) {
      final error? => Notice(error, retry: book.toggle),
      null => Center(child: cover),
    };
    final body = layout.landscape
        ? Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              SizedBox(width: math.min(box.maxWidth * .36, 260), child: said),
              SizedBox(width: box.maxWidth * .045),
              SizedBox(
                width: layout.controls(box.maxWidth),
                child: controls(1),
              ),
            ],
          )
        : ConstrainedBox(
            constraints: const BoxConstraints(
              maxWidth: ListeningMetrics.column,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                SizedBox(height: layout.height, child: said),
                SizedBox(height: layout.gapY),
                if (route != null &&
                    flight != null &&
                    (route.dockBounds != null || route.lifted != null))
                  ArrivingControls(
                    route: route,
                    phone: layout.phone,
                    distance: math.min(
                      MediaQuery.sizeOf(context).height * .65,
                      layout.height * 1.42,
                    ),
                    buildControls: controls,
                  )
                else
                  controls(1),
              ],
            ),
          );
    return Stack(
      children: [
        Positioned.fill(
          child: ListeningLayout(
            body: body,
            index: null,
            horizontal: layout.horizontal,
            foot: layout.foot,
            top: layout.top(false),
          ),
        ),
        if (!cornered)
          Align(
            alignment: Alignment.topCenter,
            child: Press(
              widget.minimize == null
                  ? context.words.clientCloseBook
                  : context.words.studyMinimize,
              _leave,
              SizedBox(
                width: 100,
                height: 44,
                child: Center(
                  child: Container(
                    width: 60,
                    height: 5,
                    decoration: BoxDecoration(
                      color: Tones.of(context).ink.withValues(alpha: .42),
                      borderRadius: BorderRadius.circular(9),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
