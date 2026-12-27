import 'dart:async';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../presets.dart';
import '../../ui/couch/keeper.dart';
import '../../ui/couch/standing.dart';

class CouchPanes extends StatefulWidget {
  const CouchPanes({
    required this.list,
    required this.detail,
    this.listWidth = 520,
    this.between = 72,
    this.enter,
    this.home,
    super.key,
  });
  final Widget list, detail;
  final double listWidth, between;
  final FocusNode? Function()? enter, home;

  @override
  State<CouchPanes> createState() => CouchPanesState();
}

class CouchPanesState extends State<CouchPanes> {
  final _list = FocusNode(
    debugLabel: 'list',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _whole = FocusNode(
    debugLabel: 'panes',
    canRequestFocus: false,
    skipTraversal: true,
  );
  final _detail = FocusNode(
    debugLabel: 'detail',
    canRequestFocus: false,
    skipTraversal: true,
  );
  FocusNode? _listAt, _detailAt, _first;
  bool _within = false;

  bool get inDetail => _detail.hasFocus;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addListener(_remember);
    _offer();
  }

  @override
  void didUpdateWidget(CouchPanes oldWidget) {
    super.didUpdateWidget(oldWidget);
    _offer();
  }

  void _offer() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted) return;
    final home = widget.home?.call();
    if (home == _first) return;
    if (_first case final old?) FocusKeeper.forget(old);
    _first = home;
    if (home != null) FocusKeeper.want(home);
  });

  @override
  void dispose() {
    FocusManager.instance.removeListener(_remember);
    if (_first case final old?) FocusKeeper.forget(old);
    _whole.dispose();
    _list.dispose();
    _detail.dispose();
    super.dispose();
  }

  bool _arrived(FocusNode now) {
    if (now == _listAt || now == _detailAt) return false;
    final wanted = widget.home?.call();
    final known = _list.traversalDescendants.contains(_listAt);
    return _go(known ? _listAt : wanted, _list);
  }

  void _remember() {
    final now = FocusManager.instance.primaryFocus;
    final was = _within;
    _within = _whole.hasFocus;
    if (now == null) return;
    if (_within && !was && _arrived(now) && !_list.hasFocus) return;
    if (_list.hasFocus) _listAt = now;
    if (_detail.hasFocus) _detailAt = now;
  }

  bool _go(FocusNode? remembered, FocusNode pane) {
    final there = pane.traversalDescendants;
    final to = there.contains(remembered) ? remembered : there.firstOrNull;
    to?.requestFocus();
    return to != null;
  }

  bool toList() => _go(_listAt, _list);

  bool toDetail() {
    final wanted = widget.enter?.call();
    final fresh = !_detail.traversalDescendants.contains(_detailAt);
    return _go(fresh ? wanted : _detailAt, _detail);
  }

  bool back() => inDetail && toList();

  KeyEventResult _upOrDown(FocusNode pane, KeyEvent event) {
    final down = event.logicalKey == LogicalKeyboardKey.arrowDown;
    final up = event.logicalKey == LogicalKeyboardKey.arrowUp;
    final now = FocusManager.instance.primaryFocus;
    if (event is KeyUpEvent || !down && !up || now?.context == null) {
      return KeyEventResult.ignored;
    }
    final here = now!.rect;
    double away(FocusNode node) => down
        ? node.rect.center.dy - here.center.dy
        : here.center.dy - node.rect.center.dy;
    double aside(FocusNode node) => (node.rect.left - here.left).abs();
    final there =
        pane.traversalDescendants
            .where(
              (node) =>
                  node != now &&
                  (down
                      ? node.rect.top >= here.bottom - 4
                      : node.rect.bottom <= here.top + 4),
            )
            .toList()
          ..sort((a, b) {
            final near = away(a) - away(b);
            return near.abs() > 8
                ? near.sign.toInt()
                : aside(a).compareTo(aside(b));
          });
    if (there.isNotEmpty) {
      there.first.requestFocus();
      return KeyEventResult.handled;
    }
    final scroll = Scrollable.maybeOf(now.context!)?.position;
    if (scroll == null) {
      return down ? KeyEventResult.handled : KeyEventResult.ignored;
    }
    final left = down ? scroll.extentAfter : scroll.extentBefore;
    if (left < 1) return down ? KeyEventResult.handled : KeyEventResult.ignored;
    unawaited(
      scroll.glide(
        down
            ? scroll.pixels + left.clamp(0, scroll.viewportDimension * .6)
            : scroll.minScrollExtent,
        motion(context, 220),
      ),
    );
    return down ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  KeyEventResult _fromList(FocusNode pane, KeyEvent event) {
    if (_upOrDown(pane, event) == KeyEventResult.handled) {
      return KeyEventResult.handled;
    }
    final ahead = Directionality.of(context) == TextDirection.ltr
        ? LogicalKeyboardKey.arrowRight
        : LogicalKeyboardKey.arrowLeft;
    if (event is KeyUpEvent || event.logicalKey != ahead) {
      return KeyEventResult.ignored;
    }
    toDetail();
    return KeyEventResult.handled;
  }

  KeyEventResult _fromDetail(FocusNode node, KeyEvent event) {
    final moved = _upOrDown(node, event) == KeyEventResult.handled;
    final up = event.logicalKey == LogicalKeyboardKey.arrowUp;
    if (moved || up && event is! KeyUpEvent) return KeyEventResult.handled;
    final ltr = Directionality.of(context) == TextDirection.ltr;
    final behind = ltr
        ? LogicalKeyboardKey.arrowLeft
        : LogicalKeyboardKey.arrowRight;
    if (event is KeyUpEvent || event.logicalKey != behind) {
      return KeyEventResult.ignored;
    }
    final now = FocusManager.instance.primaryFocus;
    if (now == null) return KeyEventResult.ignored;
    final beside = node.traversalDescendants.any((other) {
      if (other == now || other.context == null) return false;
      final level = (other.rect.center.dy - now.rect.center.dy).abs();
      if (level > now.rect.height / 2) return false;
      return ltr
          ? other.rect.center.dx < now.rect.left
          : other.rect.center.dx > now.rect.right;
    });
    if (beside) return KeyEventResult.ignored;
    toList();
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) =>
      Focus(focusNode: _whole, child: _panes());

  Widget _panes() => Row(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      SizedBox(
        width: widget.listWidth,
        child: Focus(
          focusNode: _list,
          onKeyEvent: _fromList,
          child: CouchScroll(child: widget.list),
        ),
      ),
      SizedBox(width: widget.between),
      Expanded(
        child: Focus(
          focusNode: _detail,
          onKeyEvent: _fromDetail,
          child: CouchScroll(child: widget.detail),
        ),
      ),
    ],
  );
}

class CouchScroll extends StatelessWidget {
  const CouchScroll({required this.child, super.key});
  final Widget child;

  static const lead = 34.0, tail = 92.0;
  static final double _below = Display.tv.bottom;
  static double foot(BuildContext context) => _below + 72;

  @override
  Widget build(BuildContext context) {
    final below = _below;
    return LayoutBuilder(
      builder: (context, box) => OverflowBox(
        alignment: Alignment.topCenter,
        minHeight: box.maxHeight + below,
        maxHeight: box.maxHeight + below,
        child: ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (area) => const LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color(0x00000000), Color(0xff000000)],
          ).createShader(Rect.fromLTWH(0, 0, area.width, lead)),
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: (area) =>
                const LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [Color(0xff000000), Color(0x00000000)],
                ).createShader(
                  Rect.fromLTWH(0, area.height - tail, area.width, tail),
                ),
            child: child,
          ),
        ),
      ),
    );
  }
}

class ReadStep extends StatefulWidget {
  const ReadStep(this.child, {this.focusNode, this.first = false, super.key});
  final Widget child;
  final FocusNode? focusNode;
  final bool first;

  static const inset = 26.0;

  @override
  State<ReadStep> createState() => _ReadStepState();
}

class _ReadStepState extends State<ReadStep> {
  FocusNode? _own;
  FocusNode? _wanted;
  bool _focused = false;

  FocusNode get _node =>
      widget.focusNode ?? (_own ??= FocusNode(debugLabel: 'Passage'));

  @override
  void initState() {
    super.initState();
    if (widget.first) FocusKeeper.want(_wanted = _node);
  }

  @override
  void dispose() {
    if (_wanted case final node?) FocusKeeper.forget(node);
    _own?.dispose();
    super.dispose();
  }

  double? _hidden({required bool below}) {
    final box = context.findRenderObject();
    final view = Scrollable.maybeOf(context)?.context.findRenderObject();
    if (box is! RenderBox || view is! RenderBox) return null;
    final top = box.localToGlobal(Offset.zero, ancestor: view).dy;
    return below ? top + box.size.height - view.size.height : -top;
  }

  KeyEventResult _read(FocusNode _, KeyEvent event) {
    final down = event.logicalKey == LogicalKeyboardKey.arrowDown;
    final up = event.logicalKey == LogicalKeyboardKey.arrowUp;
    if (event is KeyUpEvent || !down && !up) return KeyEventResult.ignored;
    final rest = _hidden(below: down);
    if (rest == null || rest < 8) return KeyEventResult.ignored;
    final position = Scrollable.of(context).position;
    final step = rest.clamp(0.0, position.viewportDimension * .6);
    unawaited(
      position.glide(
        (position.pixels + (down ? step : -step)).clamp(
          position.minScrollExtent,
          position.maxScrollExtent,
        ),
        motion(context, 220),
      ),
    );
    return KeyEventResult.handled;
  }

  void _shown(bool focused) {
    setState(() => _focused = focused);
    if (!focused) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_focused) return;
      final position = Scrollable.maybeOf(context)?.position;
      final box = context.findRenderObject();
      if (position == null || box is! RenderBox) return;
      final tall = box.size.height > position.viewportDimension * .7;
      Scrollable.ensureVisible(
        context,
        alignment: tall ? 0 : .3,
        duration: motion(context, 260),
        curve: curve,
      );
    });
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _node,
    autofocus: widget.first,
    onKeyEvent: _read,
    onFocusChange: _shown,
    child: DecoratedBox(
      decoration: BoxDecoration(
        color: _focused ? Tones.of(context).ink.withValues(alpha: .13) : null,
        borderRadius: BorderRadius.circular(UiCorner.group),
        border: _focused && FocusRing.wanted(context)
            ? Border.all(color: Tones.of(context).ink, width: 5)
            : null,
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: ReadStep.inset,
          vertical: 18,
        ),
        child: Standing(
          _focused,
          child: SizedBox(width: double.infinity, child: widget.child),
        ),
      ),
    ),
  );
}
