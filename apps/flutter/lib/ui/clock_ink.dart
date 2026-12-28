import 'package:flutter/widgets.dart';

import 'ground.dart';
import 'ground_sheet.dart';
import 'system_ink.dart';

typedef ShowInk = void Function(Brightness clock, Brightness buttons);

class ClockInk extends StatelessWidget {
  const ClockInk({
    required this.resting,
    required this.show,
    required this.child,
    super.key,
  });
  final Brightness resting;
  final ShowInk show;
  final Widget child;

  static const spots = [.13, .2, .8, .9];

  @override
  Widget build(BuildContext context) => GroundSheet(
    child: _Clock(resting: resting, show: show, child: child),
  );
}

class _Clock extends StatefulWidget {
  const _Clock({
    required this.resting,
    required this.show,
    required this.child,
  });
  final Brightness resting;
  final ShowInk show;
  final Widget child;

  @override
  State<_Clock> createState() => _ClockState();
}

class _ClockState extends State<_Clock> implements GroundWatcher {
  GroundView? _view;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _view?.remove(this);
    _view = GroundSheet.of(context)?..add(this);
  }

  @override
  void dispose() {
    _view?.remove(this);
    super.dispose();
  }

  @override
  void look(GroundView view, Duration now) {
    final page = view.box?.size;
    if (page == null) return widget.show(widget.resting, widget.resting);
    widget.show(_clock(view, page), _buttons(view, page));
  }

  double get _still => widget.resting == Brightness.light ? 0 : 1;

  Brightness _clock(GroundView view, Size page) {
    final height = MediaQuery.paddingOf(context).top;
    if (height <= 0) return widget.resting;
    double under(double across) {
      final spot = Offset(page.width * across, height * .56);
      return view.lightAt<Veil>(spot) ?? view.lightAt<Ground>(spot) ?? _still;
    }

    return clockInk([
      for (final across in ClockInk.spots) under(across),
    ], widget.resting);
  }

  Brightness _buttons(GroundView view, Size page) => clockInk([
    for (final spot in SystemInk.buttonSpots(
      page,
      MediaQuery.viewPaddingOf(context),
    ))
      view.lightAt<FootGround>(spot) ?? view.lightAt<Ground>(spot) ?? _still,
  ], widget.resting);

  @override
  Widget build(BuildContext context) => widget.child;
}
