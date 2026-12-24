import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class FadedPicture extends StatefulWidget {
  const FadedPicture(this.shown, {required this.child, super.key});
  final double shown;
  final Widget child;

  @override
  State<FadedPicture> createState() => _FadedPictureState();
}

class _FadedPictureState extends State<FadedPicture> {
  final _picture = SnapshotController();
  late final _painter = _FadedPainter(widget.shown);

  @override
  void initState() {
    super.initState();
    _picture.allowSnapshotting = widget.shown < 1;
  }

  @override
  void didUpdateWidget(FadedPicture old) {
    super.didUpdateWidget(old);
    _painter.shown = widget.shown;
    _picture.allowSnapshotting = widget.shown < 1;
  }

  @override
  void dispose() {
    _picture.dispose();
    _painter.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SnapshotWidget(
    controller: _picture,
    painter: _painter,
    mode: SnapshotMode.forced,
    child: widget.child,
  );
}

class _FadedPainter extends SnapshotPainter {
  _FadedPainter(this._shown);

  double _shown;
  set shown(double value) {
    if (value == _shown) return;
    _shown = value;
    notifyListeners();
  }

  @override
  void paint(
    PaintingContext context,
    Offset offset,
    Size size,
    PaintingContextCallback painter,
  ) => painter(context, offset);

  @override
  void paintSnapshot(
    PaintingContext context,
    Offset offset,
    Size size,
    ui.Image image,
    Size sourceSize,
    double pixelRatio,
  ) => context.canvas.drawImageRect(
    image,
    Offset.zero & sourceSize,
    offset & size,
    Paint()
      ..color = Color.fromRGBO(0, 0, 0, _shown)
      ..filterQuality = FilterQuality.medium,
  );

  @override
  bool shouldRepaint(_FadedPainter old) => false;
}
