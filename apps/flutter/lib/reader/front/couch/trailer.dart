import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../../data/catalog.dart';
import '../../../ui/couch/glow.dart';
import '../../../ui/tones.dart';
import '../../device_style.dart';
import '../../library_session.dart';
import 'trailer_run.dart';

class HomeTrailer extends StatefulWidget {
  const HomeTrailer(
    this.session,
    this.book, {
    required this.light,
    required this.child,
    super.key,
  });
  static const choice = 'trailers';
  final LibrarySession session;
  final CatalogBook book;
  final FocusNode light;
  final Widget child;

  @override
  State<HomeTrailer> createState() => _HomeTrailerState();
}

class _HomeTrailerState extends State<HomeTrailer>
    with SingleTickerProviderStateMixin {
  late final _run = TrailerRun(session.trailers)..addListener(_seen);
  late final AnimationController _fade = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 700),
    reverseDuration: const Duration(milliseconds: 260),
  )..addListener(() => _share?.value = Curves.easeInOut.transform(_fade.value));
  late final _changes = Listenable.merge([
    session.trailers,
    session.sounding,
    session.readingSpot,
  ]);
  AppLifecycleListener? _life;
  FilmShare? _share;
  FocusNode? _lit;
  bool _front = false, _seenHere = false, _away = false;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    _changes.addListener(_weigh);
    FocusManager.instance.addListener(_lightMoved);
    _life = AppLifecycleListener(
      onInactive: () => _leaving(away: true),
      onResume: () => _leaving(away: false),
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _share = CouchStage.filmOf(context);
    _front = ModalRoute.isCurrentOf(context) ?? true;
    _seenHere = TickerMode.valuesOf(context).enabled;
    session.trailers.choose(on: _chosen);
    if (_front && _seenHere && !session.offline) {
      unawaited(session.trailers.look());
    }
    _weighSoon();
  }

  @override
  void didUpdateWidget(HomeTrailer old) {
    super.didUpdateWidget(old);
    _weighSoon();
  }

  @override
  void dispose() {
    _changes.removeListener(_weigh);
    FocusManager.instance.removeListener(_lightMoved);
    _life?.dispose();
    _run.dispose();
    _fade.dispose();
    final share = _share;
    WidgetsBinding.instance.addPostFrameCallback((_) => share?.clear());
    super.dispose();
  }

  void _leaving({required bool away}) {
    _away = away;
    _weigh();
  }

  void _lightMoved() {
    final now = FocusManager.instance.primaryFocus;
    if (now == _lit) return;
    _lit = now;
    _weigh();
    _run.moved();
  }

  bool get _reading {
    final book = widget.book;
    return book.percent > 0 && book.percent < 100 ||
        session.readingSpot.value?.book.id == book.id;
  }

  bool get _still =>
      MediaQuery.disableAnimationsOf(context) || !Tones.of(context).isDark;

  bool get _chosen =>
      StyleScope.of(context)?.settings.chrome.enabled(HomeTrailer.choice) ??
      true;

  void _weighSoon() =>
      WidgetsBinding.instance.addPostFrameCallback((_) => _weigh());

  void _weigh() {
    if (!mounted) return;
    if (!_seenHere || _away) return _run.leave(at: TrailerSight.hidden);
    if (!_front) return _run.leave(at: TrailerSight.leaving);
    _run.card(
      widget.book.id,
      session.trailers.workOf(widget.book.id),
      allowed:
          widget.light.hasFocus &&
          _chosen &&
          !_still &&
          !_reading &&
          !session.offline &&
          !session.sounding.on,
    );
  }

  void _seen() {
    switch (_run.sight) {
      case TrailerSight.shown:
        unawaited(_fade.forward());
      case TrailerSight.leaving:
        unawaited(_fade.reverse().then((_) => _run.faded()));
      case TrailerSight.hidden:
        _fade.value = 0;
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
