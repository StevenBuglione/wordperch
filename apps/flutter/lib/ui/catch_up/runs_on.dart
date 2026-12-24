import 'package:material_ui/material_ui.dart';

class RunsOn extends StatefulWidget {
  const RunsOn({required this.child, super.key});
  final Widget child;

  @override
  State<RunsOn> createState() => _RunsOnState();
}

class _RunsOnState extends State<RunsOn> {
  static const _fade = 44.0, _soon = 10.0;
  double _before = 0, _more = 0;

  bool _seen(ScrollMetrics page) {
    final more = (page.extentAfter / _soon).clamp(0.0, 1.0);
    final before = (page.extentBefore / _soon).clamp(0.0, 1.0);
    if (more != _more || before != _before) {
      setState(() {
        _more = more;
        _before = before;
      });
    }
    return false;
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollMetricsNotification>(
        onNotification: (page) => _seen(page.metrics),
        child: NotificationListener<ScrollUpdateNotification>(
          onNotification: (page) => _seen(page.metrics),
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: (area) => LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              stops: [
                0,
                (_fade / area.height).clamp(0, .5),
                1 - (_fade / area.height).clamp(0, .5),
                1,
              ],
              colors: [
                Colors.black.withValues(alpha: 1 - _before),
                Colors.black,
                Colors.black,
                Colors.black.withValues(alpha: 1 - _more),
              ],
            ).createShader(area),
            child: widget.child,
          ),
        ),
      );
}
