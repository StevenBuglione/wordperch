import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'floating.dart';

class Afloat extends StatefulWidget {
  const Afloat({required this.child, super.key});
  final Widget child;

  @override
  State<Afloat> createState() => _AfloatState();
}

class _AfloatState extends State<Afloat> {
  final _box = GlobalKey();
  double? _foot;
  bool _glides = false, _onPage = true;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback(_follow);
  }

  double get _lowest =>
      math.max(
        MediaQuery.viewPaddingOf(context).bottom,
        MediaQuery.viewInsetsOf(context).bottom,
      ) +
      Floating.gap;

  bool _pageOnTop() {
    Route<Object?>? top;
    Navigator.maybeOf(context)?.popUntil((route) {
      top = route;
      return true;
    });
    return top == null || top is PageRoute;
  }

  void _follow(Duration _) {
    if (!mounted) return;
    WidgetsBinding.instance.addPostFrameCallback(_follow);
    final stage = Overlay.of(context).context.findRenderObject();
    final own = _box.currentContext?.findRenderObject();
    if (stage is! RenderBox || own is! RenderBox || !own.hasSize) return;
    final onPage = _pageOnTop();
    final foot =
        stage.size.height -
        Floating.foot(
          stage,
          Floating.over(stage, except: own),
          height: own.size.height,
          lowest: stage.size.height - _lowest,
        );
    final before = _foot;
    final moved = before == null || (before - foot).abs() >= .5;
    if (!moved && onPage == _onPage) return;
    setState(() {
      _glides = before != null && (before - foot).abs() > 40;
      _foot = foot;
      _onPage = onPage;
    });
  }

  @override
  Widget build(BuildContext context) => AnimatedPositioned(
    duration: _glides ? motion(context, 220) : Duration.zero,
    curve: curve,
    bottom: _foot ?? _lowest,
    left: 18,
    right: 18,
    child: Align(
      key: _box,
      alignment: Alignment.topCenter,
      heightFactor: 1,
      child: TweenAnimationBuilder(
        tween: Tween(begin: 0.0, end: _foot != null && _onPage ? 1.0 : 0.0),
        duration: motion(context, 220),
        builder: (context, shown, child) => IgnorePointer(
          ignoring: shown < .5,
          child: GlassFade(shown, child: child!),
        ),
        child: Material(type: MaterialType.transparency, child: widget.child),
      ),
    ),
  );
}
