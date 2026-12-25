import 'package:material_ui/material_ui.dart';

import '../../domain/print_camera.dart';
import '../../kit.dart';
import '../print_controller.dart';
import '../print_image.dart';

class TvPrintView extends StatelessWidget {
  const TvPrintView(
    this.controller, {
    required this.views,
    required this.current,
    required this.rtl,
    required this.camera,
    super.key,
  });
  final PrintController controller;
  final List<List<int>> views;
  final int current;
  final bool rtl;
  final PrintCamera camera;

  static List<Size> sizes(PrintController p, List<int> view, Size room) =>
      PrintCamera.fit([for (final i in view) p.layout.pages[i].ratio], room);

  @override
  Widget build(BuildContext context) {
    final near = [
      if (current > 0) current - 1,
      if (current + 1 < views.length) current + 1,
      current,
    ];
    return Stack(
      fit: StackFit.expand,
      children: [
        for (final index in near)
          _Leaf(
            key: ValueKey(views[index].join('-')),
            shown: index == current,
            child: _spread(context, index),
          ),
      ],
    );
  }

  Widget _spread(BuildContext context, int index) {
    final view = views[index], shown = index == current;
    final pages = shown ? camera.pages : sizes(controller, view, camera.screen);
    final at = shown
        ? camera
        : PrintCamera(screen: camera.screen, pages: pages, zoom: 1);
    final origin = at.origin, zoom = at.zoom;
    final order = rtl ? view.reversed : view;
    return TweenAnimationBuilder<Matrix4>(
      tween: Matrix4Tween(
        end: Matrix4.identity()
          ..translateByDouble(origin.dx, origin.dy, 0, 1)
          ..scaleByDouble(zoom, zoom, 1, 1),
      ),
      duration: motion(context, shown ? 260 : 0),
      curve: curve,
      builder: (context, matrix, child) =>
          Transform(transform: matrix, child: child),
      child: OverflowBox(
        alignment: Alignment.topLeft,
        maxWidth: double.infinity,
        maxHeight: double.infinity,
        child: RepaintBoundary(
          child: Row(
            mainAxisSize: MainAxisSize.min,
            textDirection: TextDirection.ltr,
            children: [
              for (final page in order)
                SizedBox.fromSize(
                  key: ValueKey(page),
                  size: pages[view.indexOf(page)],
                  child: PrintImage(
                    controller.reader,
                    page,
                    zoom,
                    controller.places,
                    controller.highlights,
                    (_, _) async {},
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Leaf extends StatelessWidget {
  const _Leaf({required this.shown, required this.child, super.key});
  final bool shown;
  final Widget child;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    ignoring: !shown,
    child: ExcludeSemantics(
      excluding: !shown,
      child: AnimatedOpacity(
        opacity: shown ? 1 : 0,
        duration: motion(context, 200),
        curve: Curves.easeOut,
        child: child,
      ),
    ),
  );
}
