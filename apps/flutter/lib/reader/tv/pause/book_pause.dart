import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/chapter_span.dart';
import '../../../kit.dart';
import '../../artwork.dart';
import '../../chapter_name.dart';
import '../../components.dart' show humanError, toast;
import '../../front/couch/lit.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_session.dart';
import '../../tv_controls.dart';
import '../foot.dart';
import '../side.dart';
import 'desk.dart';
import 'flight.dart';
import 'host.dart';
import 'panels.dart';
import 'people.dart';
import 'source.dart';
import 'stage.dart';
import 'view.dart';

class BookPause extends StatefulWidget {
  const BookPause(
    this.session,
    this.book,
    this.host, {
    required this.source,
    required this.playing,
    this.word,
    this.ground = false,
    this.standing = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final PauseHost host;
  final PauseSource source;
  final PausedWord? word;
  final bool ground, standing;
  final Widget Function(BuildContext context, {required bool covered}) playing;

  @override
  State<BookPause> createState() => _BookPauseState();
}

class _BookPauseState extends State<BookPause> implements PauseTrack {
  late final _people = PeopleSoFar(widget.session.peopleIn(widget.book));
  late PausePlace _place = source.place;
  late PausedWord? _word = widget.word;
  List<CatalogBook> _reading = const [];
  PauseScene? _scene;
  PausedFlight? _flight;
  Record? _drawn;

  static const _most = 12;

  PauseSource get source => widget.source;
  ReadingSession get r => source.r;
  PauseDesk get desk => widget.host.desk;
  TvControls get tv => widget.host.tv;

  bool get _paused =>
      source.paused &&
      !desk.scans &&
      !r.openOver.asking.value &&
      r.text.isNotEmpty;

  @override
  void initState() {
    super.initState();
    source.changes.addListener(_changed);
    _people.addListener(_changed);
    r.openOver.asking.addListener(_changed);
    desk
      ..take(this)
      ..addListener(_changed);
    tv.settle = desk.settle;
    unawaited(source.reach());
    if (_paused) _look();
  }

  @override
  void dispose() {
    source.changes.removeListener(_changed);
    r.openOver.asking.removeListener(_changed);
    desk.removeListener(_changed);
    if (desk.track == this) {
      desk.leave(this);
      if (tv.settle == desk.settle) tv.settle = null;
      if (r.cancelSeek == desk.back) r.cancelSeek = null;
    }
    r.playback.lead = Duration.zero;
    _people.dispose();
    _flight?.dispose();
    _scene?.dispose();
    super.dispose();
  }

  void _changed() {
    if (_paused) _place = source.place;
    unawaited(source.reach());
    if (mounted) setState(() {});
  }

  @override
  void didUpdateWidget(BookPause old) {
    super.didUpdateWidget(old);
    if (_paused) _word = widget.word;
  }

  void _look() {
    unawaited(_people.look(r.href, r.offset, again: true));
    unawaited(source.reach(again: true));
    if (_reading.isEmpty) unawaited(_others());
  }

  Future<void> _others() async {
    final Discovery home;
    try {
      home = await widget.session.home;
    } on Object catch (_) {
      return;
    }
    if (!mounted) return;
    final seen = {widget.book.id};
    setState(() {
      _reading = [
        for (final book in [
          ?home.featured,
          for (final row in home.groups['also'] ?? const <BookRow>[])
            ...row.books,
        ])
          if (book.percent > 0 && book.percent < 100 && seen.add(book.id)) book,
      ].take(_most).toList();
    });
  }

  @override
  int get first => source.runs.firstOrNull?.step ?? 0;

  @override
  int get count => source.runs.fold(0, (sum, run) => sum + run.count);

  @override
  int get here => count == 0
      ? 0
      : source.track
            .sentence(_place.offset)
            .clamp(0, source.track.sentences.length - 1);

  @override
  Future<bool>? playFrom(int step) {
    final (:section, :unit) = _placeOf(step);
    if (section != r.section) return _goTo(section, unit);
    r.seek(unit);
    return null;
  }

  Future<bool> _goTo(int section, int offset) async {
    try {
      await r.load(section, offset);
      return mounted && r.section == section;
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
      return false;
    }
  }

  SpanPlace get _here => (section: r.section, unit: _place.offset);

  SpanPlace _placeOf(int step) => switch (source.sentence(step)) {
    (:final run, :final index) => (
      section: run.section,
      unit: run.track.sentences[index].start,
    ),
    null => _here,
  };

  SpanPlace get _at => switch (desk.step) {
    final step? => _placeOf(step),
    null => _here,
  };

  void _draw(BuildContext context) {
    if (source.track.sentences.isEmpty || source.track.text != _place.text) {
      return;
    }
    final step = desk.step;
    final far = step == null ? null : source.sentence(step);
    final track = far?.run.track ?? source.track, index = far?.index ?? here;
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.3);
    final ink = Tones.couch.ink;
    final now = (track, index, step == null ? _place.word : null, scaler);
    if (now == _drawn) return;
    _drawn = now;
    _flight?.dispose();
    _scene?.dispose();
    final scene = _scene = PauseScene(
      text: track.text,
      sentences: track.sentences,
      index: index,
      word: step == null ? _place.word : null,
      area: PauseView.area,
      scaler: scaler,
      ink: ink,
    );
    _flight =
        _word == null || step != null || MediaQuery.disableAnimationsOf(context)
        ? null
        : PausedFlight(
            _word!,
            const Size(1920, 1080),
            scene,
            density: View.of(context).physicalSize.width / 1920,
          );
  }

  void _serve(BuildContext context) {
    final host = widget.host;
    final panels = BookPanels(
      context,
      widget.session,
      widget.book,
      tv,
      host.acts,
      desk,
      source,
    );
    desk
      ..buttons = panels.buttons
      ..panels = panels.all(_people.met, _reading)
      ..stays = () =>
          !mounted ||
          TvShown.of(context) ||
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context);
    r.cancelSeek = _paused && desk.closes && !TvShown.of(context)
        ? desk.back
        : r.cancelSeek == desk.back
        ? null
        : r.cancelSeek;
  }

  @override
  Widget build(BuildContext context) {
    final paused = _paused;
    if (paused) {
      _serve(context);
      if (!desk.open) {
        _look();
        r.playback.lead = motion(context, PauseStage.closes);
      }
    } else if (r.cancelSeek == desk.back) {
      r.cancelSeek = null;
    }
    return PauseStage(
      desk,
      paused: paused,
      playing: widget.playing,
      view: _view,
    );
  }

  Widget _view(BuildContext context, Animation<double> open) {
    _draw(context);
    final words = context.words, scene = _scene;
    if (scene == null) return const SizedBox.shrink();
    final said = scene.sentences[scene.index];
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: PauseView(
        desk,
        open: open,
        lead: chapterLine(words, r),
        title: widget.book.title,
        time: source.time(words, _here, _at),
        picture: Stack(
          fit: StackFit.expand,
          children: [
            if (widget.ground)
              FadeTransition(
                opacity: open,
                child: ColoredBox(
                  color: Colors.black,
                  child: BookSky(widget.session, widget.book, veil: .12),
                ),
              ),
            _cover(open),
            Semantics(
              liveRegion: true,
              label: scene.text.substring(said.start, said.end),
              child: _words(context, open, scene),
            ),
          ],
        ),
      ),
    );
  }

  Widget _cover(Animation<double> open) {
    const tall = 560.0;
    final cover = Align(
      alignment: Alignment.topRight,
      child: Padding(
        padding: EdgeInsets.only(top: PauseView.area.top, right: TvSide.edge),
        child: BookCover(
          widget.session,
          widget.book,
          tall,
          lifted: true,
          alignment: Alignment.topRight,
        ),
      ),
    );
    return widget.standing
        ? FadeTransition(
            opacity: open.drive(CurveTween(curve: const Interval(0, .3))),
            child: cover,
          )
        : PauseArrives(
            open,
            from: const Offset(70, 0),
            after: .2,
            child: cover,
          );
  }

  Widget _words(
    BuildContext context,
    Animation<double> open,
    PauseScene scene,
  ) => TweenAnimationBuilder<double>(
    key: ValueKey((scene.text, scene.index)),
    tween: Tween(begin: open.isCompleted ? 1 : 0, end: 0),
    duration: motion(context, 320),
    curve: Curves.easeOutCubic,
    builder: (_, value, child) =>
        Transform.translate(offset: Offset(0, 40 * value), child: child),
    child: RepaintBoundary(
      child: CustomPaint(
        size: Size.infinite,
        painter: PausePainter(
          scene,
          _flight,
          open,
          slides: widget.standing ? 102 : null,
        ),
      ),
    ),
  );
}
