import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class StandingTitles extends ChangeNotifier {
  final _here = <_RenderStanding>{};
  var _told = false;

  void ask() {
    if (_told) return;
    _told = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _told = false;
      if (hasListeners) notifyListeners();
    });
    WidgetsBinding.instance.ensureVisualUpdate();
  }

  ({double? foot, double shown}) over(
    RenderBox page, {
    required double within,
  }) {
    double? lowest;
    var most = 0.0;
    for (final title in _here) {
      if (!title.ready || title.shown == 0 || title._isIn(page)) continue;
      final foot = page
          .globalToLocal(title.localToGlobal(Offset(0, title.size.height)))
          .dy;
      if (foot < 0 || foot > within) continue;
      most = math.max(most, title.shown);
      if (title.reaches) lowest = math.max(lowest ?? foot, foot);
    }
    return (foot: lowest, shown: most);
  }
}

class TitleStand extends StatefulWidget {
  const TitleStand({required this.child, super.key});
  final Widget child;

  static StandingTitles? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_Stand>()?.titles;

  @override
  State<TitleStand> createState() => _TitleStandState();
}

class _TitleStandState extends State<TitleStand> {
  final titles = StandingTitles();

  @override
  void dispose() {
    titles.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => _Stand(titles, child: widget.child);
}

class _Stand extends InheritedWidget {
  const _Stand(this.titles, {required super.child});
  final StandingTitles titles;

  @override
  bool updateShouldNotify(_Stand old) => old.titles != titles;
}

class TitleShown extends InheritedWidget {
  const TitleShown(this.amount, {required super.child, super.key});
  final double amount;

  static double of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<TitleShown>()?.amount ?? 1;

  @override
  bool updateShouldNotify(TitleShown old) => old.amount != amount;
}

class Standing extends StatelessWidget {
  const Standing(this.child, {this.reaches = true, super.key});
  final Widget child;
  final bool reaches;

  @override
  Widget build(BuildContext context) => _Standing(
    TitleStand.of(context),
    TitleShown.of(context),
    reaches,
    child: child,
  );
}

class _Standing extends SingleChildRenderObjectWidget {
  const _Standing(this.titles, this.shown, this.reaches, {super.child});
  final StandingTitles? titles;
  final double shown;
  final bool reaches;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderStanding(titles, shown, reaches);

  @override
  void updateRenderObject(BuildContext context, _RenderStanding renderObject) =>
      renderObject
        ..titles = titles
        ..shown = shown
        ..reaches = reaches;
}

class _RenderStanding extends RenderProxyBox {
  _RenderStanding(this._titles, this._shown, this._reaches);

  StandingTitles? _titles;
  set titles(StandingTitles? value) {
    if (value == _titles) return;
    if (attached) _leave();
    _titles = value;
    if (attached) _arrive();
  }

  double _shown;
  double get shown => _shown;
  set shown(double value) {
    if (value == _shown) return;
    _shown = value;
    _titles?.ask();
  }

  bool _reaches;
  bool get reaches => _reaches;
  set reaches(bool value) {
    if (value == _reaches) return;
    _reaches = value;
    _titles?.ask();
  }

  bool get ready => attached && hasSize;

  bool _isIn(RenderBox page) {
    for (RenderObject? above = parent; above != null; above = above.parent) {
      if (above == page) return true;
    }
    return false;
  }

  void _arrive() => _titles
    ?.._here.add(this)
    ..ask();

  void _leave() => _titles
    ?.._here.remove(this)
    ..ask();

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    _arrive();
  }

  @override
  void detach() {
    _leave();
    super.detach();
  }

  @override
  void performLayout() {
    super.performLayout();
    _titles?.ask();
  }
}
