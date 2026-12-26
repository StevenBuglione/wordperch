import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/faded_picture.dart';
import '../ui/growing_glass.dart';
import '../ui/haptics.dart';
import '../ui/hold_slide.dart';
import 'artwork.dart';
import 'held_book.dart';
import 'held_card.dart';
import 'held_row.dart';
import 'held_shape.dart';
import 'i18n/language.dart';
import 'listening/heard_cover.dart';
import 'navigation.dart';
import 'player_seat.dart';
import 'portrait_dock.dart';

class HeldBar extends StatefulWidget {
  const HeldBar(
    this.facts, {
    required this.inset,
    required this.row,
    required this.bar,
    required this.lifted,
    required this.open,
    required this.choose,
    this.carriesCover = false,
    super.key,
  }) : grows = HeldGrowth.up,
       margin = EdgeInsets.zero,
       shown = null,
       folding = null;

  const HeldBar.below(
    this.facts, {
    required this.row,
    required this.bar,
    required this.open,
    required this.choose,
    this.margin = EdgeInsets.zero,
    this.shown,
    this.folding,
    super.key,
  }) : grows = HeldGrowth.down,
       inset = 0,
       lifted = null,
       carriesCover = false;

  final HeldBook facts;
  final double inset;
  final Widget row;
  final Widget Function(VoidCallback choices) bar;
  final Widget Function(HeldLift lift)? lifted;
  final ValueChanged<Rect?> open;
  final ValueChanged<HeldMove> choose;
  final bool carriesCover;
  final HeldGrowth grows;
  final EdgeInsets margin;
  final ValueChanged<VoidCallback?>? shown;
  final ValueChanged<Rect>? folding;

  @override
  State<HeldBar> createState() => HeldBarState();
}

class HeldBarState extends State<HeldBar> with TickerProviderStateMixin {
  late final _open = AnimationController.unbounded(vsync: this);
  late final _pull = AnimationController.unbounded(vsync: this);
  late final _swell = AnimationController.unbounded(vsync: this);
  late final _motion = Listenable.merge([_open, _pull, _swell]);
  final _portal = OverlayPortalController();
  final _scroll = ScrollController();
  final _sheet = GlobalKey(), _head = GlobalKey();
  Timer? _waits, _covering;
  int? _pointer;
  Offset _touched = Offset.zero;
  HoldSlide? _slide;
  Rect _bar = Rect.zero;
  bool _up = false, _closing = false, _pulling = false, _leaving = false;
  double _travel = 0;
  ReaderNavigation? _covered;

  bool get _still => MediaQuery.disableAnimationsOf(context);
  bool get _down => widget.grows == HeldGrowth.down;
  Size get _screen => MediaQuery.sizeOf(Navigator.of(context).context);

  @override
  void dispose() {
    _waits?.cancel();
    _covering?.cancel();
    _covered?.cover(null);
    _scroll.dispose();
    _open.dispose();
    _pull.dispose();
    _swell.dispose();
    super.dispose();
  }

  Rect? _place(GlobalKey key) =>
      switch (key.currentContext?.findRenderObject()) {
        final RenderBox box when box.hasSize =>
          box.localToGlobal(Offset.zero) & box.size,
        _ => null,
      };

  void _touch(PointerDownEvent event) {
    if (_pointer != null || _up || _still) return;
    _pointer = event.pointer;
    _touched = event.position;
    _waits?.cancel();
    _waits = Timer(const Duration(milliseconds: 130), () {
      _swell.spring(1, UiSpring.turn, still: false);
    });
  }

  void _moved(PointerMoveEvent event) {
    if (event.pointer != _pointer || _slide != null) return;
    if ((event.position - _touched).distance > 10) _rest();
  }

  void _lifted(PointerEvent event) {
    if (event.pointer != _pointer) return;
    _pointer = null;
    _rest();
    if (event is PointerCancelEvent) _slide = _slide?..cancel();
  }

  void _rest() {
    _waits?.cancel();
    if (_swell.value != 0 || _swell.isAnimating) {
      _swell.spring(0, UiSpring.release, still: false);
    }
  }

  void _held(LongPressStartDetails touch) {
    _slide = HoldSlide(context, touch.globalPosition);
    show();
  }

  void show() {
    if (_up || !widget.facts.offers) return;
    if (ModalRoute.isCurrentOf(context) != true) return;
    final box = context.findRenderObject()! as RenderBox;
    _bar = widget.margin.deflateRect(box.localToGlobal(Offset.zero) & box.size);
    _waits?.cancel();
    if (displayOf(context).mobile) Haptics.open();
    _covered = ReaderNavigation.of(context)?..cover(close);
    _portal.show();
    widget.shown?.call(close);
    setState(() {
      _up = true;
      _closing = false;
      _pulling = false;
      _travel = 0;
    });
    _pull.value = 0;
    if (_still) {
      unawaited(_open.animateTo(1, duration: crossfade));
    } else {
      _open.spring(1, UiSpring.fold, still: false);
    }
  }

  void close() => _close();

  void _close([double speed = 0]) {
    if (!_up || _closing || _leaving) return;
    _closing = true;
    _slide = null;
    setState(() {});
    _pull.spring(0, UiSpring.lower, still: _still);
    final TickerFuture gone;
    if (_still) {
      gone = _open.animateTo(0, duration: crossfade);
    } else {
      _open.addListener(_folds);
      gone = _open.animateWith(
        SpringSimulation(
          UiSpring.lower,
          _open.value,
          0,
          math.min(0, speed),
          snapToEnd: true,
        ),
      );
    }
    gone.whenComplete(() {
      if (mounted && _closing) _gone();
    }).ignore();
  }

  void _folds() {
    final sheet = _place(_sheet);
    if (sheet == null) return;
    widget.folding?.call(_shape(sheet.size).outerRect.shift(sheet.topLeft));
  }

  void _gone() {
    _open.removeListener(_folds);
    _covered?.cover(null);
    _covered = null;
    _portal.hide();
    widget.shown?.call(null);
    setState(() {
      _up = false;
      _closing = false;
      _pulling = false;
      _leaving = false;
    });
    _open.value = 0;
    _pull.value = 0;
    _travel = 0;
  }

  void _slid(LongPressMoveUpdateDetails touch) {
    final slide = _slide;
    if (slide == null || _closing || _leaving) return;
    slide.move(touch.globalPosition);
    if (_down) return;
    final edge = _place(_head)?.bottom;
    if (!slide.sliding || edge == null) return;
    final travel = edge - touch.globalPosition.dy;
    if (travel <= 0 && !_pulling) return;
    _pulling = travel > 0;
    _drawUp(math.max(0, travel));
  }

  void _letGo(LongPressEndDetails touch) {
    final slide = _slide;
    _slide = null;
    if (slide == null || _closing || _leaving) return;
    if (!_pulling) return slide.release(touch.globalPosition);
    slide.cancel();
    _pulling = false;
    _settle(touch.velocity.pixelsPerSecond.dy);
  }

  void _drawUp(double travel) {
    _travel = travel;
    if (!_still) _pull.value = travel;
  }

  void _settle(double speed) {
    if (speed < -260 || (speed < 120 && _travel >= HeldShape.commit)) {
      return unawaited(_enter());
    }
    _travel = 0;
    _pull.spring(0, UiSpring.lower, still: _still);
  }

  double get _height => _down ? _bar.height : PortraitDock.height;

  double get _fold => (_place(_sheet)?.height ?? 300) - _height;

  void _dragged(DragUpdateDetails drag) {
    if (_closing || _leaving) return;
    _travel -= drag.delta.dy * widget.grows.sign;
    if (_still) return;
    if (!_down) _pull.value = math.max(0, _travel);
    _open.value = 1 + math.min(0, _travel) / _fold;
  }

  void _dropped(DragEndDetails drag) {
    if (_closing || _leaving) return;
    final speed = (drag.primaryVelocity ?? 0) * widget.grows.sign;
    if (_travel < 0 && (speed > 260 || (speed > -120 && _travel <= -36))) {
      return _close(-speed / _fold);
    }
    if (_travel < 0 || _down) {
      _travel = 0;
      return _open.spring(1, UiSpring.fold, still: _still);
    }
    _settle(speed);
  }

  Future<void> _enter() async {
    if (_closing || _leaving || !_up) return;
    if (!_still && !_down) {
      _leaving = true;
      final left = 1 - _pull.value / HeldShape.whole;
      if (left > 0) {
        await _pull.animateTo(
          HeldShape.whole,
          duration: Duration(milliseconds: 60 + (110 * left).round()),
          curve: Curves.easeOutCubic,
        );
      }
      if (!mounted) return;
    }
    _launch();
  }

  void _launch() {
    final card = _place(_sheet);
    _leaving = true;
    widget.open(
      card == null || _still
          ? null
          : HeldShape.lifted(card, _screen, _pull.value).frame,
    );
    if (_down && !_still) {
      setState(() {});
      _covering = Timer(HeldShape.covered, _gone);
      return;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _gone();
    });
  }

  void _leave(VoidCallback then) {
    if (_closing || _leaving) return;
    _close();
    then();
  }

  void _choose(HeldMove move) {
    if (_closing || _leaving) return;
    if (move.way == widget.facts.way || (_down && move == HeldMove.about)) {
      return unawaited(_enter());
    }
    _close();
    widget.choose(move);
  }

  @override
  Widget build(BuildContext context) {
    if (_up && !_closing && !_leaving && !ModalRoute.isCurrentOf(context)!) {
      scheduleMicrotask(() {
        if (mounted) _close();
      });
    }
    return PopScope(
      canPop: !_up,
      child: GestureDetector(
        behavior: _down ? HitTestBehavior.opaque : null,
        excludeFromSemantics: true,
        onLongPressStart: _held,
        onLongPressMoveUpdate: _slid,
        onLongPressEnd: _letGo,
        child: Listener(
          onPointerDown: _touch,
          onPointerMove: _moved,
          onPointerUp: _lifted,
          onPointerCancel: _lifted,
          child: OverlayPortal(
            controller: _portal,
            overlayChildBuilder: _above,
            child: AnimatedBuilder(
              animation: _swell,
              builder: (context, bar) => Transform.translate(
                offset: Offset(
                  0,
                  -HeldShape.raised * _swell.value * widget.grows.sign,
                ),
                child: Transform.scale(
                  scale: 1 + HeldShape.grown * _swell.value,
                  child: bar,
                ),
              ),
              child: ExcludeSemantics(
                excluding: _up,
                child: HeroMode(
                  enabled: !_up,
                  child: GlassFade(
                    _up ? 0 : GlassFade.of(context),
                    child: widget.bar(show),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _above(BuildContext context) {
    final screen = _screen;
    final safe = MediaQuery.viewPaddingOf(Navigator.of(context).context);
    final edge = math.max(
      PortraitDock.edge(screen.width),
      (screen.width - PortraitDock.limit) / 2,
    );
    return IgnorePointer(
      ignoring: _closing || _leaving,
      child: GlassGroup.leave(
        child: GlassFade(
          1,
          child: Stack(
            fit: StackFit.expand,
            children: [
              ModalBarrier(
                onDismiss: close,
                semanticsLabel: context.words.commonClose,
              ),
              Positioned(
                left: edge,
                right: edge,
                top: _down ? _bar.top : null,
                bottom: _down ? null : screen.height - _bar.bottom,
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxHeight: widget.grows.room(_bar, screen, safe),
                  ),
                  child: _card(context),
                ),
              ),
              Positioned.fill(
                child: IgnorePointer(
                  child: AnimatedBuilder(
                    animation: _motion,
                    builder: (context, _) => _over(context, screen),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Rect _localBar(Size size) => widget.grows.bar(_bar, size, _screen);

  Rect _localDock(Size size) =>
      HeldShape.dock(_localBar(size), _swell.value, widget.grows);

  RRect _shape(Size size) {
    final full = Offset.zero & size;
    if (_still) {
      return RRect.fromRectAndRadius(
        full,
        const Radius.circular(HeldCardSize.corner),
      );
    }
    if (_pull.value > 0) {
      final place = _place(_sheet)!;
      final lift = HeldShape.lifted(place, _screen, _pull.value);
      return RRect.fromRectAndRadius(
        lift.frame.shift(-place.topLeft),
        Radius.circular(lift.corner),
      );
    }
    final dock = _localDock(size);
    return RRect.fromRectAndRadius(
      HeldShape.card(dock, full, _open.value),
      Radius.circular(HeldShape.corner(dock, _open.value)),
    );
  }

  double get _words => 1 - HeldShape.carried(_pull.value * 2.2);

  Widget _card(BuildContext context) => Semantics(
    scopesRoute: true,
    namesRoute: true,
    explicitChildNodes: true,
    label: context.words.readerHoldChoices(widget.facts.book.title),
    child: SlideArea(
      child: GestureDetector(
        excludeFromSemantics: true,
        onVerticalDragStart: (_) => _travel = _pull.value,
        onVerticalDragUpdate: _dragged,
        onVerticalDragEnd: _dropped,
        child: GrowingGlass.within(
          key: _sheet,
          motion: _motion,
          presence: () => _still ? _open.value.clamp(0, 1) : 1,
          shape: _shape,
          child: OnGlass(
            child: AnimatedBuilder(
              animation: _motion,
              builder: (_, face) => FadedPicture(
                _still ? _open.value.clamp(0, 1) : _words,
                child: face!,
              ),
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  SingleChildScrollView(
                    controller: _scroll,
                    primary: false,
                    physics: const ClampingScrollPhysics(),
                    child: HeldCard(
                      widget.facts,
                      head: _head,
                      shown: _open,
                      across: _still || _down ? 0 : _across,
                      settle: (at) => _still
                          ? Offset.zero
                          : -_rise(_place(_sheet)?.size ?? Size.zero, 1 - at),
                      open: () => unawaited(_enter()),
                      choose: _choose,
                      leave: _leave,
                    ),
                  ),
                  if (!_still)
                    HeldRow(
                      widget.row,
                      motion: _motion,
                      open: _open,
                      place: (size) =>
                          _localBar(size).shift(_rise(size, _open.value)),
                    ),
                  if (!_down) _cover(context),
                ],
              ),
            ),
          ),
        ),
      ),
    ),
  );

  Offset _rise(Size card, double by) =>
      Offset(0, widget.grows.rise(card, _height, HeldCardSize.head)) * by;

  double get _across =>
      (PlayerSeat.wordsOf(heard: widget.facts.heard) -
          (widget.inset +
              PlayerSeat.barOf(heard: widget.facts.heard).width +
              10)) *
      (Directionality.of(context) == TextDirection.rtl ? -1 : 1);

  Rect _jacket(Size size, TextDirection way) => HeldShape.jacket(
    _localDock(size),
    Offset.zero & size,
    _still ? 1 : _open.value,
    widget.inset,
    rtl: way == TextDirection.rtl,
    seat: widget.facts.seat,
  );

  Widget _cover(BuildContext context) {
    final way = Directionality.of(context);
    final facts = widget.facts;
    return Positioned.fill(
      child: IgnorePointer(
        child: CustomSingleChildLayout(
          delegate: HeldPlaced(
            Listenable.merge([_motion, _scroll]),
            (size) => _jacket(
              size,
              way,
            ).translate(0, _scroll.hasClients ? -_scroll.offset : 0),
          ),
          child: AnimatedBuilder(
            animation: _pull,
            child: FittedBox(
              fit: BoxFit.fill,
              child: facts.heard
                  ? HeardCover(
                      facts.session,
                      facts.book,
                      PlayerSeat.cardOf(heard: true).size,
                    )
                  : BookCover(
                      facts.session,
                      facts.book,
                      56,
                      cut: CoverCut.whole,
                    ),
            ),
            builder: (_, cover) => Visibility.maintain(
              visible: !widget.carriesCover || _pull.value <= 0,
              child: cover!,
            ),
          ),
        ),
      ),
    );
  }

  Widget _over(BuildContext context, Size screen) {
    final card = _place(_sheet);
    final lifted = widget.lifted;
    if (card == null || lifted == null || _pull.value <= 0) {
      return const SizedBox.shrink();
    }
    final jacket = _jacket(card.size, Directionality.of(context));
    final lift = HeldShape.lifted(card, screen, _pull.value);
    return Stack(
      children: [
        Positioned.fromRect(
          rect: lift.frame,
          child: lifted((
            frame: lift.frame,
            jacket: jacket.shift(card.topLeft - lift.frame.topLeft),
            corner: lift.corner,
            carried: HeldShape.carried(_pull.value),
            finished: HeldShape.finished(_pull.value),
          )),
        ),
      ],
    );
  }
}
