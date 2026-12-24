import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'ground.dart';
import 'ground_sheet.dart';

class ClockInk extends StatelessWidget {
  const ClockInk({
    required this.resting,
    required this.show,
    required this.child,
    super.key,
  });
  final Brightness resting;
  final ValueChanged<Brightness> show;
  final Widget child;

  static const spots = [.13, .2, .8, .9];

  static void onSystem(Brightness ink) => SystemChrome.setSystemUIOverlayStyle(
    ink == Brightness.light
        ? SystemUiOverlayStyle.light
        : SystemUiOverlayStyle.dark,
  );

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
  final ValueChanged<Brightness> show;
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
    final height = MediaQuery.paddingOf(context).top;
    final width = view.box?.size.width;
    if (width == null || height <= 0) return widget.show(widget.resting);
    final still = widget.resting == Brightness.light ? 0.0 : 1.0;
    double under(double across) {
      final spot = Offset(width * across, height * .56);
      return view.lightAt<Veil>(spot) ?? view.lightAt<Ground>(spot) ?? still;
    }

    widget.show(
      clockInk([
        for (final across in ClockInk.spots) under(across),
      ], widget.resting),
    );
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
