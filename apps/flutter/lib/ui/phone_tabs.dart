import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/glass_press.dart';
import 'glass_hold.dart';
import 'glass_layer.dart' show GlassBend;
import 'glass_look.dart';
import 'glass_pane.dart';
import 'ground_sheet.dart';
import 'haptics.dart';
import 'motion.dart';
import 'navigation_mark.dart';
import 'phone_tab_places.dart';
import 'press.dart';
import 'symbol_view.dart';
import 'tones.dart';
import 'typography.dart';

typedef DockButton = ({
  String title,
  IconData icon,
  VoidCallback open,
  bool selected,
});

class PhoneTabFold extends InheritedWidget {
  const PhoneTabFold({
    required this.motion,
    required this.places,
    required this.start,
    required super.child,
    super.key,
  });
  final Listenable motion;
  final PhoneTabPlaces Function(double width) places;
  final DockButton start;

  static PhoneTabFold? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneTabFold>();

  @override
  bool updateShouldNotify(PhoneTabFold old) => true;
}

Color chosenTabColor(BuildContext context) =>
    GlassLook.of(context).chosen(Tones.of(context));

final _swell = {
  Icons.auto_stories_outlined: 1.16,
  Icons.chat_bubble_outline_rounded: 1.06,
};

class PhoneTabs extends StatefulWidget {
  const PhoneTabs({
    required this.tabs,
    required this.search,
    required this.chosen,
    required this.labels,
    super.key,
  });
  final List<DockButton> tabs;
  final DockButton? search;
  final int chosen;
  final bool labels;

  @override
  State<PhoneTabs> createState() => _PhoneTabsState();
}

class _PhoneTabsState extends State<PhoneTabs>
    with TickerProviderStateMixin
    implements GroundWatcher {
  late final place = AnimationController.unbounded(
    vsync: this,
    value: math.max(0, widget.chosen).toDouble(),
  );
  late final shown = AnimationController.unbounded(
    vsync: this,
    value: widget.chosen < 0 ? 0 : 1,
  );
  late final held = AnimationController.unbounded(vsync: this)
    ..addListener(_risen);
  bool letGo = false;
  int? pointer;
  bool dragging = false;
  List<double> _labels = const [0];
  final under = ValueNotifier<double?>(null);
  late final _barHold = GlassHold(this, finishes: true),
      _searchHold = GlassHold(this, finishes: true);
  GroundView? _view;
  Rect? _chosen;
  Duration? _seen;
  int crossed = 0;

  bool get still => MediaQuery.disableAnimationsOf(context);

  @override
  void didUpdateWidget(PhoneTabs old) {
    super.didUpdateWidget(old);
    _measure();
    if (old.chosen == widget.chosen || dragging) return;
    if (widget.chosen >= 0) {
      if (old.chosen < 0) {
        place.value = widget.chosen.toDouble();
      } else {
        place.spring(widget.chosen.toDouble(), UiSpring.slide, still: still);
      }
    }
    shown.spring(widget.chosen < 0 ? 0 : 1, UiSpring.press, still: still);
  }

  @override
  void dispose() {
    place.dispose();
    shown.dispose();
    held.dispose();
    _barHold.dispose();
    _searchHold.dispose();
    _view?.remove(this);
    under.dispose();
    super.dispose();
  }

  @override
  void look(GroundView view, Duration now) {
    final chosen = _chosen;
    if (!GroundView.due(_seen, now)) return;
    _seen = now;
    final box = context.findRenderObject(), sheet = view.box;
    if (chosen == null || sheet == null) return;
    if (box is! RenderBox || !box.attached || !box.hasSize) return;
    final area = MatrixUtils.transformRect(box.getTransformTo(sheet), chosen);
    final grey = view.greyUnder(area)?.seen;
    under.value = grey == null ? null : (grey * 32).round() / 32;
  }

  TabRow _tabs(double width) => TabRow(width, _labels);

  void _measure() {
    final scale = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.35);
    _labels = [
      for (final tab in widget.tabs)
        if (widget.labels) _wide(tab.title, scale) else 0,
    ];
  }

  double _wide(String title, TextScaler scale) {
    final painter = TextPainter(
      text: TextSpan(
        text: title,
        style: type(10, optical: true, weight: FontWeight.w600, tracking: .05),
      ),
      textDirection: Directionality.of(context),
      textScaler: scale,
      maxLines: 1,
    )..layout();
    final wide = painter.width;
    painter.dispose();
    return wide;
  }

  double _at(double x, double width) {
    final logical = Directionality.of(context) == TextDirection.rtl
        ? width - x
        : x;
    return _tabs(width).indexAt(logical);
  }

  void _touch(PointerDownEvent event, double width) {
    if (widget.chosen < 0 || pointer != null) return;
    pointer = event.pointer;
    letGo = false;
    crossed = _at(event.localPosition.dx, width).round();
    held.spring(1, UiSpring.touch, still: still);
    place.spring(crossed.toDouble(), UiSpring.press, still: still);
  }

  void _lift(PointerEvent event) {
    if (event.pointer != pointer) return;
    pointer = null;
    if (dragging) return;
    if (still || held.peaked) {
      held.spring(0, UiSpring.slide, still: still);
    } else {
      letGo = true;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || dragging || pointer != null || widget.chosen < 0) return;
      if (crossed == widget.chosen) return;
      place.spring(widget.chosen.toDouble(), UiSpring.slide, still: still);
    });
  }

  void _risen() {
    if (!letGo || !held.peaked) return;
    letGo = false;
    held.spring(0, UiSpring.slide, still: false);
  }

  void _begin(DragStartDetails event, double width) {
    if (widget.chosen < 0) return;
    dragging = true;
    letGo = false;
    held.spring(1, UiSpring.touch, still: still);
    place.spring(
      _at(event.localPosition.dx, width),
      UiSpring.follow,
      still: still,
    );
  }

  void _drag(DragUpdateDetails event, double width) {
    if (!dragging) return;
    final at = _at(event.localPosition.dx, width);
    if (at.round() != crossed) {
      crossed = at.round();
      Haptics.selection();
    }
    place.spring(at, UiSpring.follow, still: still);
  }

  void _end({bool choose = false}) {
    if (!dragging) return;
    dragging = false;
    held.spring(0, UiSpring.slide, still: still);
    final target = choose ? crossed : widget.chosen;
    if (target >= 0) {
      place.spring(target.toDouble(), UiSpring.slide, still: still);
    }
    if (choose && target != widget.chosen) widget.tabs[target].open();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _measure();
    _view?.remove(this);
    _view = GroundSheet.of(context)?..add(this);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final fold = PhoneTabFold.of(context);
      return SizedBox(
        height: PhoneTabPlaces.height,
        width: box.maxWidth,
        child: AnimatedBuilder(
          animation: Listenable.merge([
            place,
            shown,
            held,
            fold?.motion,
            GlassBend.ready,
            _barHold.motion,
            _searchHold.motion,
          ]),
          builder: (context, _) => _bar(
            context,
            fold?.places(box.maxWidth) ??
                PhoneTabPlaces.open(
                  box.maxWidth,
                  search: widget.search != null,
                ),
            fold?.start,
          ),
        ),
      );
    },
  );

  Widget _bar(BuildContext context, PhoneTabPlaces places, DockButton? start) {
    final folded = places.folded.clamp(0.0, 1.0);
    final row = places.row, look = places.search;
    final search = widget.search;
    final chosen = _capsule(row.size, places.full, folded);
    final strength =
        _strength(folded) *
        (GlassLook.lensOf(context) == null
            ? 1
            : 1 - held.value.clamp(0.0, 1.0));
    _chosen = widget.chosen < 0
        ? null
        : _directed(chosen.shift(row.topLeft), places.full);
    final marked = _shaded(context) && places.presence > 0 && strength > 0;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(
          child: IgnorePointer(
            child: GlassPane(
              shapes: (size) => [
                if (places.presence > 0)
                  GlassShape(
                    _barHold.place(_directed(row, size.width)),
                    _barHold.place(row).shortestSide / 2,
                    presence: places.presence,
                  ),
                if (look != null)
                  GlassShape(
                    _searchHold.place(_directed(look, size.width)),
                    _searchHold.place(look).shortestSide / 2,
                  ),
              ],
              melt: () => places.melt,
              mark: marked
                  ? (size) => GlassShape(
                      _barHold.carry(
                        _directed(row, size.width),
                        _directed(chosen.shift(row.topLeft), size.width),
                      ),
                      _barHold.carry(row, chosen.shift(row.topLeft)).height / 2,
                      presence: strength * places.presence,
                    )
                  : null,
            ),
          ),
        ),
        if (places.presence > 0)
          PositionedDirectional(
            start: row.left,
            top: row.top,
            width: row.width,
            height: row.height,
            child: Opacity(
              opacity: places.presence,
              child: Groundless(
                child: _holding(
                  _barHold,
                  Builder(
                    builder: (context) {
                      final tabs = _row(
                        context,
                        row.size,
                        places.full,
                        folded,
                        start,
                      );
                      return folded == 0
                          ? tabs
                          : ClipRRect(
                              borderRadius: BorderRadius.circular(
                                row.height / 2,
                              ),
                              child: tabs,
                            );
                    },
                  ),
                ),
              ),
            ),
          ),
        if (look != null && search != null)
          PositionedDirectional(
            start: look.left,
            top: look.top,
            width: look.width,
            height: look.height,
            child: Semantics(
              selected: search.selected,
              child: _holding(
                _searchHold,
                Press(
                  search.title,
                  search.open,
                  Groundless(
                    child: Center(
                      child: Builder(
                        builder: (context) {
                          final tone = Tones.of(context);
                          return SymbolView(
                            WpSymbol.find,
                            size: 32,
                            weight: SymbolWeight.medium,
                            color: search.selected
                                ? chosenTabColor(context)
                                : tone.ink,
                          );
                        },
                      ),
                    ),
                  ),
                  grow: false,
                  pointerFeedback: false,
                ),
              ),
            ),
          ),
      ],
    );
  }

  Widget _holding(GlassHold hold, Widget child) => Listener(
    onPointerDown: (event) => hold.press(event, still: still),
    onPointerMove: (event) => hold.move(event, still: still),
    onPointerUp: hold.release,
    onPointerCancel: hold.release,
    child: GlassCarry(hold, child: child),
  );

  bool _shaded(BuildContext context) =>
      GlassLook.of(context).bends && GlassBend.ready.value != null;

  static double _gone(double folded) =>
      const Interval(.05, .5).transform(folded);

  double _strength(double folded) =>
      shown.value.clamp(0.0, 1.0) * (1 - _gone(folded));

  Rect _capsule(Size size, double full, double folded) {
    final row = _tabs(full);
    final lens = held.value.clamp(0.0, 1.0);
    final speed = place.isAnimating ? place.velocity.abs() : 0.0;
    final stretch = still ? 0.0 : math.min(speed * .028, .32);
    final at = place.value.clamp(-.12, widget.tabs.length - .88);
    final middle = row.center(at);
    final open = row.capsule(at);
    final wide = open + (size.height - 8 - open) * folded;
    return Rect.fromCenter(
      center: Offset(
        middle + (size.height / 2 - middle) * folded,
        size.height / 2,
      ),
      width: wide * (1 + stretch) + GlassPress.swell * lens,
      height: (size.height - 8) * (1 - stretch * .34) + GlassPress.swell * lens,
    );
  }

  Rect _directed(Rect rect, double width) =>
      Directionality.of(context) == TextDirection.rtl
      ? Rect.fromLTWH(width - rect.right, rect.top, rect.width, rect.height)
      : rect;

  Widget _row(
    BuildContext context,
    Size size,
    double full,
    double folded,
    DockButton? start,
  ) {
    final tone = Tones.of(context);
    final row = _tabs(full);
    final chosen = widget.chosen;
    final gone = _gone(folded);
    final lens = held.value.clamp(0.0, 1.0);
    final bent = GlassLook.lensOf(context);
    final glass = GlassLook.of(context);
    final capsule = _capsule(size, full, folded);
    final fade = _strength(folded);

    Widget mark(int i) {
      final tab = widget.tabs[i];
      final mine = i == chosen;
      final near = (1 - (place.value - i).abs() * 1.5).clamp(0.0, 1.0);
      final tinted = near * shown.value.clamp(0.0, 1.0);
      Color color(double? grey) =>
          Color.lerp(tone.ink, glass.chosen(tone, grey), tinted)!;
      Widget colored(Widget Function(Color color) child) => tinted > 0
          ? ValueListenableBuilder(
              valueListenable: under,
              builder: (_, grey, _) => child(color(grey)),
            )
          : child(tone.ink);
      final kept = mine && chosen >= 0;
      final grown = 1 + .1 * lens * near;
      final middle = row.center(i.toDouble());
      final room = row.capsule(i.toDouble());
      final (from, to) = row.touch(i);
      final aside = middle - (from + to) / 2;
      final across = Directionality.of(context) == TextDirection.rtl
          ? -aside
          : aside;
      final x = kept
          ? middle + (size.height / 2 - middle) * folded
          : middle - (middle - size.height / 2) * folded * .5;
      final large = MediaQuery.textScalerOf(context).scale(1) > 1.5;
      final icon = large ? 25.0 : 27.0;
      return PositionedDirectional(
        key: ValueKey(tab.title),
        start: from + x - middle,
        width: to - from,
        top: 0,
        bottom: 0,
        child: IgnorePointer(
          ignoring: folded > .5,
          child: ExcludeSemantics(
            excluding: folded > .5,
            child: Opacity(
              opacity: kept ? 1 : 1 - gone,
              child: Semantics(
                selected: mine,
                child: Press(
                  tab.title,
                  () {
                    if (!mine) Haptics.selection();
                    tab.open();
                  },
                  Transform(
                    alignment: Alignment.center,
                    transform: Matrix4.translationValues(across, 0, 0)
                      ..scaleByDouble(grown, grown, 1, 1),
                    child: OverflowBox(
                      minWidth: 0,
                      maxWidth: room,
                      minHeight: 0,
                      maxHeight: PhoneTabPlaces.height,
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          colored(
                            (color) => Transform.scale(
                              scale: large ? 1 : _swell[tab.icon] ?? 1.12,
                              alignment: Alignment(0, .75 * (1 - folded)),
                              child: NavigationMark(tab.icon, color, icon),
                            ),
                          ),
                          if (widget.labels)
                            ClipRect(
                              child: Align(
                                alignment: Alignment.topCenter,
                                heightFactor: 1 - folded,
                                child: Opacity(
                                  opacity: 1 - gone,
                                  child: colored(
                                    (color) => _label(tab.title, color, room),
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ),
                  grow: false,
                  pointerFeedback: false,
                ),
              ),
            ),
          ),
        ),
      );
    }

    return Stack(
      clipBehavior: Clip.none,
      children: [
        if (fade > 0 && lens < 1 && !_shaded(context))
          Positioned.fromRect(
            rect: _directed(capsule, size.width),
            child: DecoratedBox(
              key: const ValueKey('tab-lens'),
              decoration: ShapeDecoration(
                shape: StadiumBorder(
                  side: GlassLook.clear(context)
                      ? BorderSide.none
                      : BorderSide(color: tone.ink, width: 1.2),
                ),
                color: tabMark(tone).withValues(
                  alpha: tabMark(tone).a * fade * (bent == null ? 1 : 1 - lens),
                ),
              ),
            ),
          ),
        Listener(
          onPointerDown: folded > 0 ? null : (e) => _touch(e, size.width),
          onPointerUp: _lift,
          onPointerCancel: _lift,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            dragStartBehavior: DragStartBehavior.down,
            onHorizontalDragStart: folded > 0
                ? null
                : (e) => _begin(e, size.width),
            onHorizontalDragUpdate: folded > 0
                ? null
                : (e) => _drag(e, size.width),
            onHorizontalDragEnd: (_) => _end(choose: true),
            onHorizontalDragCancel: _end,
            child: Stack(
              fit: StackFit.expand,
              clipBehavior: Clip.none,
              children: [for (var i = 0; i < widget.tabs.length; i++) mark(i)],
            ),
          ),
        ),
        if (bent != null && lens > .01)
          Positioned.fill(
            child: IgnorePointer(
              child: GlassPane(
                apart: true,
                look: bent,
                presence: () => lens,
                shapes: (size) => [
                  GlassShape(
                    _directed(capsule, size.width),
                    capsule.height / 2,
                  ),
                ],
              ),
            ),
          ),
        if (start != null && folded > 0) ...[
          if (chosen < 0)
            Positioned.fill(
              child: IgnorePointer(
                child: Opacity(
                  opacity: gone,
                  child: Center(
                    child: NavigationMark(start.icon, tone.ink, 24),
                  ),
                ),
              ),
            ),
          if (folded > .5)
            Positioned.fill(
              child: Press(
                start.title,
                start.open,
                const SizedBox.expand(),
                grow: false,
              ),
            ),
        ],
      ],
    );
  }

  Widget _label(String title, Color color, double room) =>
      MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.35,
        child: SizedBox(
          width: room - 4,
          height: 12 * MediaQuery.textScalerOf(context).scale(1).clamp(1, 1.35),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: text(
              title,
              10,
              weight: FontWeight.w600,
              height: 1.2,
              color: color,
              tracking: .05,
              lines: 1,
            ),
          ),
        ),
      );
}
