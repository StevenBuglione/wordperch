import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/couch/bands.dart';
import '../../ui/couch/follow.dart';

typedef CouchPart = ({Key key, Widget child});

class CouchReading extends StatefulWidget {
  const CouchReading(this.parts, {this.width = 1240, super.key});
  final List<CouchPart> parts;
  final double width;

  @override
  State<CouchReading> createState() => CouchReadingState();
}

class CouchReadingState extends State<CouchReading> {
  static const _top = 84.0, _bottom = 96.0;
  final _scroll = ScrollController();
  final _view = GlobalKey();
  final _whole = FocusNode(
    debugLabel: 'reading',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _text = FocusNode(debugLabel: 'text', skipTraversal: true);
  Rect? _mark;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_lost);
    _lost();
  }

  @override
  void dispose() {
    FocusManager.instance.removeListener(_lost);
    _scroll.dispose();
    _whole.dispose();
    _text.dispose();
    super.dispose();
  }

  void _lost() {
    final now = FocusManager.instance.primaryFocus;
    if (now is FocusScopeNode) {
      WidgetsBinding.instance
        ..addPostFrameCallback((_) => _start())
        ..ensureVisualUpdate();
    }
  }

  void _start() {
    if (!mounted || _whole.hasFocus || !_scroll.hasClients) return;
    final now = FocusManager.instance.primaryFocus;
    if (now != _whole.enclosingScope) return;
    final tall = _scroll.position.viewportDimension;
    final seen = _whole.traversalDescendants.where((node) {
      final place = node == _text ? null : _place(node);
      return place != null && _seen(place, tall);
    });
    (seen.firstOrNull ?? _text).requestFocus();
  }

  void showEnd() {
    if (!_scroll.hasClients) return;
    Follow.to(context, _scroll.position, _scroll.position.maxScrollExtent);
  }

  Future<void> show(Key part) async {
    final at = widget.parts.indexWhere((made) => made.key == part);
    if (at < 0) return;
    for (var tries = 0; tries < 24; tries++) {
      if (!mounted || !_scroll.hasClients) return;
      final position = _scroll.position;
      final built = _built();
      if (built.isEmpty) return;
      final tall = position.viewportDimension;
      final double to;
      if (built[at] case final top?) {
        to = position.pixels + top - tall * .3;
      } else if (tries == 0) {
        to = position.maxScrollExtent * at / widget.parts.length;
      } else {
        final ahead = at > built.keys.reduce((a, b) => a > b ? a : b);
        to = position.pixels + (ahead ? tall : -tall);
      }
      position.jumpTo(
        to.clamp(position.minScrollExtent, position.maxScrollExtent),
      );
      if (built[at] != null) return;
      await WidgetsBinding.instance.endOfFrame;
    }
  }

  Map<int, double> _built() {
    final view = _view.currentContext;
    final frame = view?.findRenderObject();
    final built = <int, double>{};
    if (view == null || frame is! RenderBox) return built;
    final places = {for (final (i, part) in widget.parts.indexed) part.key: i};
    void look(Element element) {
      final at = places[element.widget.key];
      if (at == null) return element.visitChildren(look);
      final box = element.findRenderObject();
      if (box is RenderBox && box.attached && box.hasSize) {
        built[at] = box.localToGlobal(Offset.zero, ancestor: frame).dy;
      }
    }

    view.visitChildElements(look);
    return built;
  }

  Rect? _place(FocusNode node) {
    final box = node.context?.findRenderObject();
    final view = _view.currentContext?.findRenderObject();
    if (box is! RenderBox || view is! RenderBox) return null;
    if (!box.attached || !box.hasSize) return null;
    return box.localToGlobal(Offset.zero, ancestor: view) & box.size;
  }

  bool _seen(Rect place, double tall) =>
      place.top >= 0 &&
      (place.bottom <= tall - 24 || place.top <= tall * .35) &&
      place.bottom > 0;

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (!CouchKeys.moves(event) || !CouchKeys.upright(key)) {
      return KeyEventResult.ignored;
    }
    if (!_scroll.hasClients) return KeyEventResult.handled;
    final position = _scroll.position;
    if (event is KeyRepeatEvent && position.isScrollingNotifier.value) {
      return KeyEventResult.handled;
    }
    final down = key == LogicalKeyboardKey.arrowDown;
    final now = FocusManager.instance.primaryFocus;
    final reading = now == null || now == _text;
    final here = reading ? null : _place(now);
    final from =
        here ??
        _mark?.shift(Offset(0, -position.pixels)) ??
        const Rect.fromLTWH(0, -1, 0, 0);
    final tall = position.viewportDimension;
    final next = <(FocusNode, Rect)>[];
    for (final node in _whole.traversalDescendants) {
      if (node == _text || node == now) continue;
      final place = _place(node);
      if (place == null || !_seen(place, tall)) continue;
      final ahead = down
          ? place.top >= from.bottom - 4
          : reading
          ? place.top <= from.top + 4
          : place.bottom <= from.top + 4;
      if (ahead) next.add((node, place));
    }
    if (next.isNotEmpty) {
      next.sort((a, b) {
        final apart = down ? a.$2.top - b.$2.top : b.$2.top - a.$2.top;
        return apart.abs() > 8
            ? apart.sign.toInt()
            : a.$2.left.compareTo(b.$2.left);
      });
      final (node, place) = next.first;
      _mark = place.shift(Offset(0, position.pixels));
      node.requestFocus();
      return KeyEventResult.handled;
    }
    final left = down ? position.extentAfter : position.extentBefore;
    if (left < 1) return KeyEventResult.handled;
    final step = (down ? 1 : -1) * left.clamp(0, tall * .6).toDouble();
    if (here != null) {
      _mark = here.shift(Offset(0, position.pixels));
      final after = here.shift(Offset(0, -step));
      if (!_seen(after, tall)) _text.requestFocus();
    }
    Follow.to(context, position, position.pixels + step);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _whole,
    onKeyEvent: _key,
    child: Focus(
      focusNode: _text,
      includeSemantics: false,
      child: ListView.builder(
        key: _view,
        controller: _scroll,
        physics: const ClampingScrollPhysics(),
        scrollCacheExtent: const ScrollCacheExtent.pixels(900),
        padding: const EdgeInsets.only(top: _top, bottom: _bottom),
        itemCount: widget.parts.length,
        findChildIndexCallback: (key) {
          final at = widget.parts.indexWhere((part) => part.key == key);
          return at < 0 ? null : at;
        },
        itemBuilder: (_, i) => Center(
          key: widget.parts[i].key,
          child: SizedBox(width: widget.width, child: widget.parts[i].child),
        ),
      ),
    ),
  );
}
